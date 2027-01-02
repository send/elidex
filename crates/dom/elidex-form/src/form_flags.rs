//! The three flags of a form that keep an algorithm from starting inside itself: *firing
//! submission events* and *constructing entry list* (HTML §4.10.22.3), and *locked for
//! reset* (HTML §4.10.3).
//!
//! Each flag is a marker on the form, and one function sets and clears it. Script runs
//! between the two: the listeners of `invalid` and `submit`, the ones of `formdata`, and
//! the ones of `reset`.

use std::marker::PhantomData;

use elidex_ecs::{DocumentEncoding, EcsDom, Entity};
use elidex_script_session::MutationRecord;

use crate::{collect_entry_list, reset_form, FormDataEntry};

/// The form is *firing submission events*.
#[derive(Default)]
pub(crate) struct FiringSubmissionEvents;

/// The form is *constructing entry list*.
#[derive(Default)]
pub(crate) struct ConstructingEntryList;

/// The form is *locked for reset*.
#[derive(Default)]
pub(crate) struct LockedForReset;

/// A flag `M` that is set on `form` until this value is dropped. It holds the host of the
/// DOM, which the steps under the flag use through it.
struct Raised<'a, H: ?Sized, M: Default + Send + Sync + 'static> {
    host: &'a mut H,
    dom: fn(&mut H) -> &mut EcsDom,
    form: Entity,
    flag: PhantomData<M>,
}

impl<'a, H: ?Sized, M: Default + Send + Sync + 'static> Raised<'a, H, M> {
    fn on(host: &'a mut H, dom: fn(&mut H) -> &mut EcsDom, form: Entity) -> Self {
        let _ = dom(host).world_mut().insert_one(form, M::default());
        Self {
            host,
            dom,
            form,
            flag: PhantomData,
        }
    }
}

impl<H: ?Sized, M: Default + Send + Sync + 'static> Drop for Raised<'_, H, M> {
    fn drop(&mut self) {
        // A listener can have destroyed the form.
        let world = (self.dom)(self.host).world_mut();
        let _ = world.remove_one::<M>(self.form);
    }
}

/// HTML §4.10.22.3 steps 2, 5.1, 5.2 and 5.7 around `steps`, which are the steps between
/// them: the validation and the `submit` event. `dom` gives the DOM of `host`.
///
/// `None`, without `steps`, if `form` is constructing its entry list or is firing
/// submission events: the submission returns.
pub fn during_submission_events<H: ?Sized, R>(
    host: &mut H,
    dom: fn(&mut H) -> &mut EcsDom,
    form: Entity,
    steps: impl FnOnce(&mut H) -> R,
) -> Option<R> {
    let world = dom(host).world();
    if world.satisfies::<&ConstructingEntryList>(form)
        || world.satisfies::<&FiringSubmissionEvents>(form)
    {
        return None;
    }
    let raised = Raised::<_, FiringSubmissionEvents>::on(host, dom, form);
    Some(steps(raised.host))
}

/// The engine that fires the events of a form.
pub trait FormEventSink {
    /// An entry list as the engine holds it.
    type EntryList;
    /// An error that ends the algorithm. An exception of a listener is none.
    type Error;

    /// The DOM of the form.
    fn dom(&mut self) -> &mut EcsDom;

    /// HTML §4.10.22.4 steps 6, 7 and 9: fire `formdata` at `form` with a `FormData` of
    /// `entries`, and return a copy of its entry list after the event.
    ///
    /// # Errors
    ///
    /// The engine could not run the event.
    fn fire_formdata(
        &mut self,
        form: Entity,
        entries: Vec<FormDataEntry>,
    ) -> Result<Self::EntryList, Self::Error>;

    /// HTML §4.10.23 step 1: fire `reset` at `form`. Whether no listener canceled it.
    ///
    /// # Errors
    ///
    /// The engine could not run the event.
    fn fire_reset(&mut self, form: Entity) -> Result<bool, Self::Error>;
}

/// *Constructing the entry list* (HTML §4.10.22.4). `None` if `form` is constructing its
/// entry list (step 1). See [`collect_entry_list`] for `submitter` and `encoding`.
///
/// # Errors
///
/// The one of [`FormEventSink::fire_formdata`].
pub fn construct_entry_list<S: FormEventSink>(
    sink: &mut S,
    form: Entity,
    submitter: Option<Entity>,
    encoding: DocumentEncoding,
) -> Result<Option<S::EntryList>, S::Error> {
    if sink.dom().world().satisfies::<&ConstructingEntryList>(form) {
        return Ok(None);
    }
    let raised = Raised::<_, ConstructingEntryList>::on(sink, S::dom, form);
    let entries = collect_entry_list(raised.host.dom(), form, submitter, encoding);
    raised.host.fire_formdata(form, entries).map(Some)
}

/// The method `reset()` of a form (HTML §4.10.3). Nothing happens if `form` is locked for
/// reset. Gives the child-list records of [`reset_form`] to deliver.
///
/// # Errors
///
/// The one of [`FormEventSink::fire_reset`].
pub fn form_reset_method<S: FormEventSink>(
    sink: &mut S,
    form: Entity,
) -> Result<Vec<MutationRecord>, S::Error> {
    if sink.dom().world().satisfies::<&LockedForReset>(form) {
        return Ok(Vec::new());
    }
    let raised = Raised::<_, LockedForReset>::on(sink, S::dom, form);
    run_form_reset(raised.host, form)
}

/// *Reset* a form (HTML §4.10.23). The lock is the one of the method: a reset button does
/// not ask for it.
fn run_form_reset<S: FormEventSink>(
    sink: &mut S,
    form: Entity,
) -> Result<Vec<MutationRecord>, S::Error> {
    Ok(if sink.fire_reset(form)? {
        reset_form(sink.dom(), form)
    } else {
        Vec::new()
    })
}

#[cfg(test)]
mod tests {
    use std::panic::{catch_unwind, AssertUnwindSafe};

    use elidex_ecs::Attributes;

    use super::*;
    use crate::test_support::attached_element;
    use crate::FormControlState;

    /// A DOM with a form, and what its `formdata` and `reset` events do.
    struct Engine {
        dom: EcsDom,
        on_event: fn(&mut Engine, Entity) -> Result<(), &'static str>,
    }

    impl FormEventSink for Engine {
        type EntryList = usize;
        type Error = &'static str;

        fn dom(&mut self) -> &mut EcsDom {
            &mut self.dom
        }

        fn fire_formdata(
            &mut self,
            form: Entity,
            entries: Vec<FormDataEntry>,
        ) -> Result<usize, &'static str> {
            (self.on_event)(self, form).map(|()| entries.len())
        }

        fn fire_reset(&mut self, form: Entity) -> Result<bool, &'static str> {
            (self.on_event)(self, form).map(|()| true)
        }
    }

    fn engine(on_event: fn(&mut Engine, Entity) -> Result<(), &'static str>) -> (Engine, Entity) {
        let mut dom = EcsDom::new();
        let form = dom.create_element_ownerless_fixture("form", Attributes::default());
        (Engine { dom, on_event }, form)
    }

    fn fire<R>(
        engine: &mut Engine,
        form: Entity,
        steps: impl FnOnce(&mut Engine) -> R,
    ) -> Option<R> {
        during_submission_events(engine, Engine::dom, form, steps)
    }

    fn construct(engine: &mut Engine, form: Entity) -> Result<Option<usize>, &'static str> {
        construct_entry_list(engine, form, None, DocumentEncoding::default())
    }

    #[test]
    fn a_submission_is_refused_while_the_form_fires_or_constructs() {
        let (mut engine, form) = engine(|engine, form| {
            assert_eq!(fire(engine, form, |_| ()), None);
            assert_eq!(construct(engine, form), Ok(None));
            // A refused call leaves the flag of the outer one.
            assert_eq!(construct(engine, form), Ok(None));
            Ok(())
        });
        let inner = fire(&mut engine, form, |engine| {
            assert_eq!(fire(engine, form, |_| ()), None);
            assert_eq!(fire(engine, form, |_| ()), None);
            construct(engine, form)
        });
        assert_eq!(inner, Some(Ok(Some(0))));
        assert_eq!(fire(&mut engine, form, |_| 1), Some(1));
    }

    #[test]
    fn another_form_is_not_refused() {
        let (mut engine, form) = engine(|engine, _| {
            let other = engine
                .dom
                .create_element_ownerless_fixture("form", Attributes::default());
            engine.on_event = |_, _| Ok(());
            assert_eq!(fire(engine, other, |_| 1), Some(1));
            assert_eq!(construct(engine, other), Ok(Some(0)));
            Ok(())
        });
        assert_eq!(construct(&mut engine, form), Ok(Some(0)));
    }

    #[test]
    fn an_error_and_an_unwind_clear_the_flag() {
        let (mut engine, form) = engine(|_, _| Err("sink"));
        assert_eq!(construct(&mut engine, form), Err("sink"));
        assert_eq!(construct(&mut engine, form), Err("sink"));
        for _ in 0..2 {
            let result = fire(&mut engine, form, |_| Err::<(), _>("steps"));
            assert_eq!(result, Some(Err("steps")));
        }

        engine.on_event = |_, _| panic!("in the event");
        for _ in 0..2 {
            let unwound = catch_unwind(AssertUnwindSafe(|| construct(&mut engine, form)));
            assert!(unwound.is_err());
            let unwound = catch_unwind(AssertUnwindSafe(|| {
                fire(&mut engine, form, |_| -> u8 { panic!("in the steps") })
            }));
            assert!(unwound.is_err());
        }
        engine.on_event = |_, _| Ok(());
        assert_eq!(construct(&mut engine, form), Ok(Some(0)));
    }

    #[test]
    fn the_method_reset_is_locked_and_the_algorithm_is_not() {
        fn locked(engine: &Engine, form: Entity) -> bool {
            engine.dom.world().satisfies::<&LockedForReset>(form)
        }
        fn type_text(engine: &mut Engine, form: Entity) {
            let input = engine.dom.get_first_child(form).unwrap();
            let world = engine.dom.world_mut();
            let mut state = world.get::<&mut FormControlState>(input).unwrap();
            state.set_value("typed".to_string());
        }
        fn value(engine: &Engine, form: Entity) -> String {
            let input = engine.dom.get_first_child(form).unwrap();
            let state = engine.dom.world().get::<&FormControlState>(input);
            state.unwrap().value().into_owned()
        }
        fn nested(engine: &mut Engine, form: Entity) {
            assert!(locked(engine, form));
            type_text(engine, form);
            // A locked form fires no second `reset`: the error of this event would be seen.
            engine.on_event = |_, _| Err("fired");
            assert!(form_reset_method(engine, form).unwrap().is_empty());
            assert!(locked(engine, form));
            assert_eq!(value(engine, form), "typed");

            assert!(run_form_reset(engine, form).is_err());
            assert!(locked(engine, form));
            assert_eq!(value(engine, form), "typed");

            engine.on_event = |_, _| Ok(());
            assert!(run_form_reset(engine, form).is_ok());
            assert!(locked(engine, form));
            assert_eq!(value(engine, form), "default");
        }
        let (mut engine, form) = engine(|engine, form| {
            nested(engine, form);
            Ok(())
        });
        let input = attached_element(&mut engine.dom, "input", &[("value", "default")]);
        assert!(engine.dom.append_child(form, input));
        assert!(form_reset_method(&mut engine, form).is_ok());
        assert!(!locked(&engine, form));

        type_text(&mut engine, form);
        engine.on_event = |_, _| Err("event");
        assert!(form_reset_method(&mut engine, form).is_err());
        assert!(!locked(&engine, form));
        assert_eq!(value(&engine, form), "typed");

        engine.on_event = |_, _| Ok(());
        assert!(form_reset_method(&mut engine, form).is_ok());
        assert_eq!(value(&engine, form), "default");
    }

    #[test]
    fn a_form_can_be_destroyed_under_its_flag() {
        let (mut engine, form) = engine(|engine, form| {
            assert!(engine.dom.destroy_entity(form));
            Ok(())
        });
        assert_eq!(construct(&mut engine, form), Ok(Some(0)));
        assert!(!engine.dom.contains(form));
    }
}
