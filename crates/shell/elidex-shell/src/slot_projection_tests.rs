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

#[test]
fn live_cssom_rechecks_assignment_fallback_and_document() {
    let mut p =
        build_pipeline_interactive("<div style='font-size:17px' id=h><b id=y></b></div>", "");
    eval(
        &mut p,
        r"
        var host = document.getElementById('h'), member = document.getElementById('y');
        var root = host.attachShadow({mode:'open', slotAssignment:'manual'});
        var first = document.createElement('slot'), second = document.createElement('slot');
        first.setAttribute('style', 'font-size:31px');
        second.setAttribute('style', 'font-size:23px');
        root.appendChild(first); root.appendChild(second);
        var fallback = document.createElement('i'), child = document.createElement('em');
        fallback.appendChild(child); first.appendChild(fallback); first.assign(member);

        var d = getComputedStyle(member), dh = getComputedStyle(host);
        var dz = getComputedStyle(fallback), dw = getComputedStyle(child);
        function font(decl, expected) {
            var actual = decl.getPropertyValue('font-size');
            if (actual !== expected) throw new Error('expected '+expected+' got '+actual);
        }
        window.clearFirst = function() {
            font(d,'31px'); first.assign(); font(d,'');
            font(getComputedStyle(document.createElement('span')),'');
        };
        window.transfer = function() {
            font(dz,'31px'); font(dw,'31px');
            first.assign(member); font(dz,''); font(dw,'');
            second.assign(member);
        };
        window.adoptHost = function() {
            font(d,'23px'); font(dh,'17px'); font(dz,'31px'); font(dw,'31px');
            var inert = new DOMParser().parseFromString('<body></body>', 'text/html');
            inert.body.appendChild(host);
            if (host.getRootNode({composed:true}) !== inert || member.getRootNode({composed:true}) !== inert)
                throw new Error('adopted nodes must share the inert document root');
            if (host.parentNode !== inert.body || member.parentNode !== host || second.assignedNodes({flatten:true})[0] !== member)
                throw new Error('adoption lost structural membership: '+(host.parentNode===inert.body)+','+(member.parentNode===host)+','+(second.assignedNodes({flatten:true})[0]===member));
            font(d,''); font(dh,'');
            document.body.appendChild(host);
        };
        window.restored = function() { font(d,'23px'); font(dh,'17px'); };
    ",
    );
    for step in [
        "window.clearFirst()",
        "window.transfer()",
        "window.adoptHost()",
        "window.restored()",
    ] {
        re_render(&mut p);
        eval(&mut p, step);
    }
}

#[test]
fn detached_clones_acquire_only_destination_assignments() {
    let mut p =
        build_pipeline_interactive("<div id=a><b id=x slot=n></b></div><div id=b></div>", "");
    eval(
        &mut p,
        r"
        var a = document.getElementById('a'), b = document.getElementById('b');
        var x = document.getElementById('x'), s = document.createElement('slot');
        s.name = 'n';
        a.attachShadow({mode:'open'}).appendChild(s);
        var y = x.cloneNode(false), t = s.cloneNode(false);
        if (x === y || s === t || y.parentNode || t.parentNode ||
            t.assignedNodes().length || t.assignedNodes({flatten:true}).length ||
            s.assignedNodes()[0] !== x) throw new Error('detached clone inherited assignment');
        b.attachShadow({mode:'open'}).appendChild(t);
        b.appendChild(y);
        if (s.assignedNodes()[0] !== x || t.assignedNodes()[0] !== y)
            throw new Error('destination assignment');
    ",
    );
}
