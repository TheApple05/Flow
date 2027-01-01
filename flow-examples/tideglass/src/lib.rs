//! Client-only example. The event contains a copy of the local sample.
use mod_api::*;
use std::sync::{
    Arc,
    atomic::{AtomicU64, Ordering},
};
pub mod api;
#[derive(Default)]
struct Tideglass {
    samples: Arc<AtomicU64>,
    underwater: Arc<AtomicU64>,
}

#[mod_api::horizon_mod]
impl Hooks for Tideglass {
    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        let samples = self.samples.clone();
        let underwater = self.underwater.clone();
        api::OPTICS.listen(r, Listen::default(), move |_, v| {
            samples.fetch_add(1, Ordering::Relaxed);
            v.tint = [0.72, 1.08, 1.17];
            v.fog_distance = 1.42 - 0.55 * v.sediment;
            v.clarity = 1.43;
            v.reflection = 0.52;
            v.foam = 1.30;
            if v.wet {
                underwater.fetch_add(1, Ordering::Relaxed);
                v.pipeline = "tideglass:gauge".to_owned();
            }
        });
    }
    fn register_client_commands(
        &self,
        _: &mut dyn ClientHost,
        e: &mut RegisterClientCommandsEvent<'_>,
    ) {
        e.commands.push(Command::new("tideglass status"));
    }
    fn command(&self, h: &mut dyn ClientHost, e: &mut CommandEvent<'_>) -> Flow {
        let Some(cmd) = h.client_session().client_command_invocation(e.command) else {
            return Flow::Continue;
        };
        if cmd.literals.as_slice() != ["tideglass", "status"] {
            return Flow::Continue;
        }
        let line = format!(
            "Tideglass samples={} underwater={}",
            self.samples.load(Ordering::Relaxed),
            self.underwater.load(Ordering::Relaxed)
        );
        let _ = h.chat_line_tagged("tideglass", Text::literal(line));
        Flow::Cancel
    }
    fn register_render_pipelines(
        &self,
        _: &RegistrationContext,
        e: &mut RegisterRenderPipelinesEvent<'_>,
    ) {
        let id = Identifier::parse("tideglass:gauge").unwrap();
        e.pipelines.push(
            RenderPipeline::new(
                id.clone(),
                id,
                PipelineBlend::Translucent,
                WorldDepth::Tested,
            )
            .reads_scene_depth()
            .writes_depth()
            .optional(),
        );
    }
}
