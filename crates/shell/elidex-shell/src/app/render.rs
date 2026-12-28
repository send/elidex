//! GPU initialization and frame rendering.

use std::sync::Arc;

use accesskit::ActionRequest;
use winit::event_loop::ActiveEventLoop;
use winit::window::WindowAttributes;

use elidex_render::Picture;
use wgpu::{Instance, InstanceDescriptor};

use super::tab::Tab;
use super::unload_prompt::UnloadPrompt;
use super::RenderState;
use crate::chrome::{ChromeAction, ChromeState, TabBarInfo, TabBarPosition};
use crate::ipc::UnloadAnswer;

/// Create the window, GPU context, and Vello renderer.
///
/// Returns `None` (with a message printed to stderr) if any step fails.
pub(super) fn try_init_render_state(event_loop: &ActiveEventLoop) -> Option<RenderState> {
    // Window must be initially invisible for AccessKit adapter initialization.
    let window = event_loop
        .create_window(
            WindowAttributes::default()
                .with_title("elidex")
                .with_visible(false)
                .with_inner_size(winit::dpi::LogicalSize::new(
                    crate::DEFAULT_VIEWPORT_WIDTH,
                    crate::DEFAULT_VIEWPORT_HEIGHT,
                )),
        )
        .inspect_err(|e| eprintln!("Failed to create window: {e}"))
        .ok()
        .map(Arc::new)?;

    // Initialize AccessKit adapter before showing the window.
    let a11y_adapter = accesskit_winit::Adapter::with_direct_handlers(
        event_loop,
        &window,
        NoopActivationHandler,
        NoopActionHandler,
        NoopDeactivationHandler,
    );

    // Now show the window.
    window.set_visible(true);

    let instance = Instance::new(InstanceDescriptor::new_without_display_handle_from_env());
    let surface = instance
        .create_surface(Arc::clone(&window))
        .inspect_err(|e| eprintln!("Failed to create wgpu surface: {e}"))
        .ok()?;

    let size = window.inner_size();
    let gpu = crate::gpu::create_gpu_context(&instance, &surface, size.width, size.height)
        .or_else(|| {
            eprintln!("Failed to initialize GPU context (no compatible adapter or device)");
            None
        })?;

    let renderer = elidex_render::VelloRenderer::new(&gpu.device)
        .inspect_err(|e| eprintln!("Failed to create Vello renderer: {e}"))
        .ok()?;
    let blitter = wgpu::util::TextureBlitter::new(&gpu.device, gpu.surface_format);

    // egui initialization.
    let egui_ctx = egui::Context::default();
    #[allow(clippy::cast_possible_truncation)]
    let scale = window.scale_factor() as f32;
    let egui_state = egui_winit::State::new(
        egui_ctx.clone(),
        egui::ViewportId::ROOT,
        &*window,
        Some(scale),
        None,
        Some(gpu.device.limits().max_texture_dimension_2d as usize),
    );
    let egui_renderer = egui_wgpu::Renderer::new(
        &gpu.device,
        gpu.surface_format,
        egui_wgpu::RendererOptions {
            depth_stencil_format: None,
            msaa_samples: 1,
            dithering: true,
            ..Default::default()
        },
    );

    Some(RenderState {
        window,
        _instance: instance,
        surface,
        gpu,
        renderer,
        blitter,
        repaint: super::repaint::Repaint::default(),
        egui_ctx,
        egui_state,
        egui_renderer,
        chrome_fonts: super::chrome_fonts::ChromeFonts::default(),
        a11y_adapter,
    })
}

/// Stub activation handler — returns `None` so the platform adapter
/// uses a placeholder tree until we send the first real update.
struct NoopActivationHandler;

impl accesskit::ActivationHandler for NoopActivationHandler {
    fn request_initial_tree(&mut self) -> Option<accesskit::TreeUpdate> {
        None
    }
}

/// Stub action handler for assistive technology action requests.
///
/// `AccessKit` forwards AT requests (e.g. `VoiceOver`, NVDA) as `ActionRequest`s.
/// The actions that need handling for full accessibility support are:
///
/// - `Focus`: Move DOM focus to the target node (requires sending a
///   `BrowserToContent::FocusNode(entity)` message in threaded mode).
/// - `Default` (activate): Simulate a click on the target node.
/// - `ScrollIntoView`: Scroll the viewport to make the target visible.
/// - `SetValue`: Update the value of form controls (input, textarea).
/// - `SetTextSelection`: Set the text cursor/selection range.
/// - `Increment`/`Decrement`: Adjust range inputs, spinners.
///
/// These require routing from the browser thread to the content thread
/// (similar to keyboard/mouse events via `BrowserToContent` IPC). Currently
/// all requests are silently ignored since the DOM focus and scroll systems
/// are not yet accessible from this handler's context.
struct NoopActionHandler;

impl accesskit::ActionHandler for NoopActionHandler {
    fn do_action(&mut self, _request: ActionRequest) {
        // AT action requests are not yet routed to the content thread.
        // See struct-level doc comment for the required implementation plan.
    }
}

/// Stub deactivation handler — nothing to clean up.
struct NoopDeactivationHandler;

impl accesskit::DeactivationHandler for NoopDeactivationHandler {
    fn deactivate_accessibility(&mut self) {
        // No-op.
    }
}

/// Render egui output (tessellation, texture upload, render pass).
fn render_egui_output(
    state: &mut RenderState,
    encoder: &mut wgpu::CommandEncoder,
    frame_view: &wgpu::TextureView,
    full_output: egui::FullOutput,
) {
    let width = state.gpu.surface_config.width;
    let height = state.gpu.surface_config.height;

    state
        .egui_state
        .handle_platform_output(&state.window, full_output.platform_output);

    let clipped_primitives = state
        .egui_ctx
        .tessellate(full_output.shapes, full_output.pixels_per_point);

    let screen_descriptor = egui_wgpu::ScreenDescriptor {
        size_in_pixels: [width, height],
        pixels_per_point: full_output.pixels_per_point,
    };

    for (id, image_delta) in &full_output.textures_delta.set {
        state
            .egui_renderer
            .update_texture(&state.gpu.device, &state.gpu.queue, *id, image_delta);
    }

    let user_cmd_bufs = state.egui_renderer.update_buffers(
        &state.gpu.device,
        &state.gpu.queue,
        encoder,
        &clipped_primitives,
        &screen_descriptor,
    );
    if !user_cmd_bufs.is_empty() {
        state.gpu.queue.submit(user_cmd_bufs);
    }

    {
        let mut render_pass = encoder
            .begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("egui_render_pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: frame_view,
                    resolve_target: None,
                    depth_slice: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                ..Default::default()
            })
            .forget_lifetime();

        state
            .egui_renderer
            .render(&mut render_pass, &clipped_primitives, &screen_descriptor);
    }

    for id in &full_output.textures_delta.free {
        state.egui_renderer.free_texture(id);
    }
}

/// Render the picture with Vello, blit to surface, run an egui callback, and present.
///
/// Shared by both `handle_redraw` and `handle_redraw_with_tabs`. The `egui_fn`
/// closure receives the egui context and should build any UI panels; its return
/// value is forwarded to the caller.
fn with_frame<T: Default>(
    state: &mut RenderState,
    picture: &Picture,
    content: Option<elidex_render::ContentPlacement>,
    egui_fn: impl FnOnce(&mut egui::Ui) -> T,
) -> T {
    let width = state.gpu.surface_config.width;
    let height = state.gpu.surface_config.height;

    // Keep draining content outside this function while presentation is paused.
    if !state.repaint.begin_frame() || width == 0 || height == 0 {
        return T::default();
    }

    // Render the picture to an intermediate texture. `content` places the
    // page's list at the content-area origin + scale (clipped); `None` paints
    // it full-surface at the identity transform (legacy/inline). The blit below
    // stays full-surface either way — the offset/scale live in the scene.
    let texture = match state.renderer.render(
        &state.gpu.device,
        &state.gpu.queue,
        picture,
        width,
        height,
        content,
    ) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("Vello render error: {e}");
            return T::default();
        }
    };

    // Get the surface frame.
    // wgpu 29: get_current_texture() returns CurrentSurfaceTexture enum (not Result).
    let frame = match state.surface.get_current_texture() {
        wgpu::CurrentSurfaceTexture::Success(f) | wgpu::CurrentSurfaceTexture::Suboptimal(f) => f,
        wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
            state.gpu.reconfigure(&state.surface);
            state.window.request_redraw();
            return T::default();
        }
        // wgpu 29 CurrentSurfaceTexture: retry a timeout later. Occlusion
        // waits for an external redraw (exposure, resize, input or content).
        wgpu::CurrentSurfaceTexture::Occluded => return T::default(),
        wgpu::CurrentSurfaceTexture::Timeout => {
            state.repaint.retry_timeout(std::time::Instant::now());
            return T::default();
        }
        wgpu::CurrentSurfaceTexture::Validation => {
            eprintln!("Surface validation error");
            return T::default();
        }
    };

    let frame_view = frame
        .texture
        .create_view(&wgpu::TextureViewDescriptor::default());
    let source_view = texture.create_view(&wgpu::TextureViewDescriptor::default());

    let mut encoder = state
        .gpu
        .device
        .create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("blit_encoder"),
        });
    state
        .blitter
        .copy(&state.gpu.device, &mut encoder, &source_view, &frame_view);

    // Run egui UI callback.
    let raw_input = state.egui_state.take_egui_input(&state.window);
    let mut result = T::default();
    let mut egui_fn = Some(egui_fn);
    let full_output = state.egui_ctx.run_ui(raw_input, |ui| {
        if let Some(f) = egui_fn.take() {
            result = f(ui);
        }
    });

    state
        .repaint
        .after_frame(&full_output, std::time::Instant::now());
    if state
        .chrome_fonts
        .add_missing(&state.egui_ctx, &full_output.shapes, || {
            elidex_text::FontDatabase::system()
        })
    {
        state.window.request_redraw();
    }
    render_egui_output(state, &mut encoder, &frame_view, full_output);

    state.gpu.queue.submit(std::iter::once(encoder.finish()));
    frame.present();

    result
}

/// What the user did in the chrome during one pass of egui.
#[derive(Default)]
pub(super) struct TabsOutput {
    /// The answer to the prompt of the active tab.
    pub(super) answer: Option<UnloadAnswer>,
    pub(super) actions: Vec<ChromeAction>,
}

/// Build the tab bar, the chrome bar and the open prompt of the active tab.
pub(super) fn tabs_ui(
    ui: &mut egui::Ui,
    chrome: &mut ChromeState,
    can_go_back: bool,
    can_go_forward: bool,
    mut prompt: Option<&mut UnloadPrompt>,
    tab_infos: &[TabBarInfo],
    tab_position: TabBarPosition,
) -> TabsOutput {
    let by_key = prompt
        .as_ref()
        .and_then(|prompt| prompt.read_keys(ui.ctx()));
    let mut actions = Vec::new();
    // Tab bar (must be added before chrome bar for correct Top layout).
    if let Some(action) = crate::chrome::build_tab_bar(ui, tab_infos, tab_position) {
        actions.push(action);
    }
    // Chrome bar (address + nav buttons).
    if let Some(action) = chrome.build(ui, can_go_back, can_go_forward) {
        actions.push(action);
    }
    let by_click = prompt.as_mut().and_then(|prompt| prompt.show(ui));
    TabsOutput {
        answer: by_key.or(by_click),
        actions,
    }
}

/// Render the active tab with the tab bar, the chrome bar and its prompt.
///
/// Used in threaded (multi-tab) mode.
pub(super) fn handle_redraw_with_tabs(
    state: &mut RenderState,
    tab: &mut Tab,
    content: Option<elidex_render::ContentPlacement>,
    tab_infos: &[TabBarInfo],
    tab_position: TabBarPosition,
) -> TabsOutput {
    with_frame(state, &tab.picture, content, |ui| {
        tabs_ui(
            ui,
            &mut tab.chrome,
            tab.can_go_back,
            tab.can_go_forward,
            tab.unload_prompt.as_mut(),
            tab_infos,
            tab_position,
        )
    })
}

/// Render the picture to the window surface, optionally with an egui chrome overlay.
///
/// When `chrome` is provided, the chrome UI is built and rendered on top of
/// the Vello content using `LoadOp::Load` to preserve the blit output.
/// Returns any [`ChromeAction`] requested by the user.
pub(super) fn handle_redraw(
    state: &mut RenderState,
    picture: &Picture,
    chrome: Option<&mut ChromeState>,
    can_go_back: bool,
    can_go_forward: bool,
) -> Option<ChromeAction> {
    // Legacy/inline + empty-tab fallback paint full-surface at identity (no
    // chrome inset to reserve).
    with_frame(state, picture, None, |ui| {
        chrome.and_then(|chrome| chrome.build(ui, can_go_back, can_go_forward))
    })
}
