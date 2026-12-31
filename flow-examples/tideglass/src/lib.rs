//! Client-only example. The event contains a copy of the local sample.
use mod_api::*;
pub mod api;
#[derive(Default)]
struct Tideglass;

#[mod_api::horizon_mod]
impl Hooks for Tideglass {
    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        api::OPTICS.listen(r, Listen::default(), |_, v| {
            v.tint = [0.72, 1.08, 1.17];
            v.fog_distance = 1.42 - 0.55 * v.sediment;
            v.clarity = 1.43;
            v.reflection = 0.52;
            v.foam = 1.30;
            if v.wet {
                v.pipeline = "tideglass:gauge".to_owned();
            }
        });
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
