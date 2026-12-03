//! JS host appends, live assignment queries and rendering share one projection per phase.

use super::{build_pipeline_interactive, re_render, PipelineResult};

fn eval(pipeline: &mut PipelineResult, script: &str) {
    let result = pipeline.eval_script(script);
    assert!(result.error.is_none(), "{:?}", result.error);
}

fn work(pipeline: &PipelineResult) -> [usize; 3] {
    let [installs, temporary] = pipeline.dom.slot_reader_work_fixture();
    [
        pipeline.dom.slot_projection_work_fixture()[0],
        installs,
        temporary,
    ]
}

#[test]
fn script_appends_share_assignment_work_across_query_and_paint() {
    for count in [16, 32] {
        for manual in [false, true] {
            for (midpoint_query, flush_each) in [(false, false), (true, false), (false, true)] {
                let mut pipeline = build_pipeline_interactive("<div id='host'></div>", "");
                let mode = if manual { "manual" } else { "named" };
                eval(
                    &mut pipeline,
                    &format!(
                        r"
                    var host = window.testHost = document.getElementById('host');
                    var root = host.attachShadow({{mode:'open', slotAssignment:'{mode}'}});
                    var slots = [], members = window.testMembers = [];
                    for (var i=0; i<{count}; i++) {{
                        var s = document.createElement('slot'), m = document.createElement('span');
                        s.name = 'slot' + i;
                        m.setAttribute('slot', s.name);
                        root.appendChild(s);
                        if ({manual}) s.assign(m);
                        slots.push(s); members.push(m);
                    }}
                    window.checkMembers = function(n) {{
                        for (var j=0; j<slots.length; j++) {{
                            var nodes = slots[j].assignedNodes({{flatten:true}});
                            if (j<n ? nodes.length!==1 || nodes[0]!==members[j] : nodes.length!==0)
                                throw new Error('wrong member at ' + j);
                        }}
                    }}
                "
                    ),
                );
                re_render(&mut pipeline);
                for i in 0..count {
                    let before = work(&pipeline);
                    eval(
                        &mut pipeline,
                        &format!("window.testHost.appendChild(window.testMembers[{i}])"),
                    );
                    let [builds, installs, temporary] = before;
                    let writer = usize::from(!manual);
                    assert_eq!(
                        work(&pipeline),
                        [builds + writer, installs + writer, temporary]
                    );
                    if flush_each || i + 1 == count || (midpoint_query && i + 1 == count / 2) {
                        if flush_each || i + 1 == count {
                            re_render(&mut pipeline);
                            assert_eq!(work(&pipeline), [builds + 1, installs + 1, temporary]);
                        }
                        let query = format!("window.checkMembers({})", i + 1);
                        eval(&mut pipeline, &query);
                        assert_eq!(work(&pipeline), [builds + 1, installs + 1, temporary]);
                        eval(&mut pipeline, &query);
                        assert_eq!(work(&pipeline), [builds + 1, installs + 1, temporary]);
                    }
                }
                // Invalidate the attachment and compare the same JS identities after
                // a fresh production derivation, outside the measured phase.
                let host = pipeline.dom.find_by_id(pipeline.document, "host").unwrap();
                pipeline.dom.rev_version(host);
                eval(&mut pipeline, &format!("window.checkMembers({count})"));
            }
        }
    }
}
