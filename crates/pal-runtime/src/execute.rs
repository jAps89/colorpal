use std::io::{self, Write};

use pal_render::{RenderFrame, RenderScene, render_frame_to_ansi, render_scene_to_ansi};

pub fn serialize_frame_once(frame: &RenderFrame) -> String {
    render_frame_to_ansi(frame)
}

pub fn serialize_scene_once(scene: &RenderScene) -> String {
    render_scene_to_ansi(scene)
}

pub fn write_frame_once<W: Write>(frame: &RenderFrame, mut writer: W) -> io::Result<()> {
    writer.write_all(serialize_frame_once(frame).as_bytes())
}

pub fn write_scene_once<W: Write>(scene: &RenderScene, mut writer: W) -> io::Result<()> {
    writer.write_all(serialize_scene_once(scene).as_bytes())
}

#[cfg(test)]
mod tests {
    use pal_core::{
        CapabilityTierName, HandoffNeighborResolution, MaterializedDocument, OverflowFragment,
        OverflowFragmentKind, OverflowMode, PlaceholderOverflowApplication,
        ScopeOverflowApplication, Span,
    };
    use pal_render::{RenderPlacement, compose_materialized_scene};

    use super::{serialize_frame_once, serialize_scene_once, write_scene_once};

    fn sample_span() -> Span {
        Span {
            start: 0,
            end: 0,
            start_line: 0,
            end_line: 0,
        }
    }

    #[test]
    fn serializes_scene_once_to_single_string() {
        let scene = compose_materialized_scene(
            &MaterializedDocument {
                expanded_source: "hello".to_string(),
                original_lines: vec!["hello".to_string()],
                output_lines: vec!["hello".to_string()],
                operations: Vec::new(),
                scope_outputs: Vec::new(),
                overflow_applications: Vec::new(),
                diagnostics: Vec::new(),
                overflow_mode: OverflowMode::Clip,
            },
            RenderPlacement::from(&pal_core::RenderTarget::default()),
            CapabilityTierName::Plain,
            None,
            None,
            true,
        );

        assert_eq!(serialize_scene_once(&scene), "hello");
        assert_eq!(serialize_frame_once(&scene.frames[0]), "hello");
    }

    #[test]
    fn writing_scene_once_emits_same_content() {
        let scene = compose_materialized_scene(
            &MaterializedDocument {
                expanded_source: "hello".to_string(),
                original_lines: vec!["hello".to_string()],
                output_lines: vec!["hello".to_string()],
                operations: Vec::new(),
                scope_outputs: Vec::new(),
                overflow_applications: Vec::new(),
                diagnostics: Vec::new(),
                overflow_mode: OverflowMode::Clip,
            },
            RenderPlacement::from(&pal_core::RenderTarget::default()),
            CapabilityTierName::Plain,
            None,
            None,
            true,
        );

        let mut bytes = Vec::new();
        write_scene_once(&scene, &mut bytes).expect("write succeeds");

        assert_eq!(String::from_utf8(bytes).expect("utf8"), "hello");
    }

    #[test]
    fn deferred_overflow_metadata_survives_scene_serialization_without_execution() {
        let overflow_applications = vec![ScopeOverflowApplication {
            scope_id: 7,
            target_range: sample_span(),
            placeholders: vec![PlaceholderOverflowApplication::Handoff(
                pal_core::HandoffOverflowApplication {
                    placeholder_key: "name".to_string(),
                    pending: vec![OverflowFragment {
                        kind: OverflowFragmentKind::ExtraLine,
                        source_line_index: 1,
                        source_column: 0,
                        value: "carry".to_string(),
                    }],
                    neighbor_resolution: HandoffNeighborResolution::Deferred,
                },
            )],
        }];
        let scene = compose_materialized_scene(
            &MaterializedDocument {
                expanded_source: "preview".to_string(),
                original_lines: vec!["preview".to_string()],
                output_lines: vec!["preview".to_string()],
                operations: Vec::new(),
                scope_outputs: Vec::new(),
                overflow_applications: overflow_applications.clone(),
                diagnostics: Vec::new(),
                overflow_mode: OverflowMode::Handoff,
            },
            RenderPlacement::from(&pal_core::RenderTarget::default()),
            CapabilityTierName::Plain,
            None,
            None,
            true,
        );

        assert_eq!(serialize_scene_once(&scene), "preview");
        assert_eq!(scene.frames[0].overflow_mode, Some(OverflowMode::Handoff));
        assert_eq!(scene.frames[0].overflow_applications, overflow_applications);
    }
}
