//! The game's look: flat, bright colours with strong ink outlines.
//!
//! - **Flat colours.** Everything is unlit. Light is baked into each face as
//!   one of three hard bands ([`band`]), so every triangle is one solid
//!   colour and nothing is smoothly shaded. No sky fog either.
//! - **Ink.** A post-process pass on the main camera draws a dark line where
//!   depth jumps (silhouettes) or the surface turns sharply (creases), using
//!   the main depth buffer and the normal prepass. See `outline.wesl`.
//!   There is no depth prepass: WebGL2 can't copy depth textures.

use bevy::asset::embedded_asset;
use bevy::core_pipeline::prepass::{NormalPrepass, ViewPrepassTextures};
use bevy::core_pipeline::{Core3dSystems, FullscreenShader, schedule::Core3d};
use bevy::mesh::VertexAttributeValues;
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use bevy::render::{
    Render, RenderApp, RenderStartup, RenderSystems,
    extract_component::{
        ComponentUniforms, DynamicUniformIndex, ExtractComponent, ExtractComponentPlugin,
        UniformComponentPlugin,
    },
    render_resource::{
        binding_types::{sampler, texture_2d, texture_depth_2d, uniform_buffer},
        *,
    },
    renderer::{RenderContext, RenderDevice, ViewQuery},
    view::{ViewDepthStencilTexture, ViewTarget},
};

/// Ink: the outline colour, also used for HUD borders and text.
pub const INK: Color = Color::srgb(0.106, 0.082, 0.188);

/// The palette. Bright, saturated, no in-between shades.
pub mod palette {
    use bevy::prelude::Color;

    pub const SKY: Color = Color::srgb(0.56, 0.83, 1.0);
    pub const MEADOW: Color = Color::srgb(0.37, 0.75, 0.35);
    pub const HIGH_GRASS: Color = Color::srgb(0.64, 0.75, 0.36);
    pub const ROCK: Color = Color::srgb(0.82, 0.53, 0.44);
    pub const HIGH_ROCK: Color = Color::srgb(0.71, 0.56, 0.68);
    pub const SNOW: Color = Color::WHITE;
    pub const SAND: Color = Color::srgb(1.0, 0.85, 0.55);
    pub const WATER: Color = Color::srgb(0.23, 0.65, 1.0);
    pub const LILAC: Color = Color::srgb(0.79, 0.65, 1.0);
    pub const HULL: Color = Color::srgb(0.9, 0.91, 0.94);
    pub const CANOPY: Color = Color::srgb(0.62, 0.95, 1.0);
    pub const GUNMETAL: Color = Color::srgb(0.36, 0.37, 0.45);
    pub const FLAME: Color = Color::srgb(1.0, 0.55, 0.26);
    pub const YELLOW: Color = Color::srgb(1.0, 0.88, 0.4);
    pub const PINK: Color = Color::srgb(1.0, 0.36, 0.56);
    pub const MINT: Color = Color::srgb(0.48, 0.88, 0.76);
    pub const BLUE: Color = Color::srgb(0.37, 0.78, 1.0);
}

/// Where the sun is, pointing towards it. Baked into face colours.
pub fn sun() -> Vec3 {
    Vec3::new(-0.45, 0.8, 0.4).normalize()
}

/// Brightness of a face with outward normal `n`: one of three hard steps.
pub fn band(n: Vec3, light: Vec3) -> f32 {
    let d = n.dot(light);
    if d > 0.55 {
        1.0
    } else if d > 0.15 {
        0.8
    } else {
        0.62
    }
}

/// Bake banded light into a flat-shaded triangle list as vertex colours
/// (grey levels; the material's colour tints them). `light` is in the
/// mesh's own frame. Indexed meshes are split so every face has its own
/// vertices.
pub fn bake_bands(mut mesh: Mesh, light: Vec3) -> Mesh {
    if mesh.indices().is_some() {
        mesh.duplicate_vertices();
    }
    mesh.compute_flat_normals();
    let Some(VertexAttributeValues::Float32x3(normals)) = mesh.attribute(Mesh::ATTRIBUTE_NORMAL)
    else {
        return mesh;
    };
    let colours: Vec<[f32; 4]> = normals
        .iter()
        .map(|&n| {
            // Vertex colours are linear.
            let k = band(Vec3::from(n), light).powf(2.2);
            [k, k, k, 1.0]
        })
        .collect();
    mesh.with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colours)
}

/// An unlit flat-colour material.
pub fn flat(colour: Color) -> StandardMaterial {
    StandardMaterial { base_color: colour, unlit: true, ..default() }
}

/// A flat HUD panel: solid fill, ink border and a hard ink drop shadow.
/// The node needs a `border` for the outline to show.
pub fn panel(fill: Color) -> impl Bundle {
    (BackgroundColor(fill), BorderColor::all(INK), BoxShadow::new(INK, px(4), px(4), px(0), px(0)))
}

/// Border width and corner radius for [`panel`] nodes.
pub const PANEL_BORDER: f32 = 3.0;
pub const PANEL_RADIUS: f32 = 6.0;

/// Ink line width in logical pixels.
const LINE_WIDTH: f32 = 3.0;

/// Turns the ink pass on for a camera. Add it with [`outlined_camera`].
#[derive(Component, Clone, Copy, ExtractComponent, ShaderType)]
#[extract_app(RenderApp)]
pub struct OutlineSettings {
    pub ink: Vec4,
    /// Line width in physical pixels; follows the screen's scale factor.
    pub thickness: f32,
    pub near: f32,
    pub crease_far: f32,
    pub _pad: f32,
}

impl Default for OutlineSettings {
    fn default() -> Self {
        Self {
            ink: LinearRgba::from(INK).to_vec4(),
            thickness: LINE_WIDTH,
            near: 0.1,
            crease_far: 1400.0,
            _pad: 0.0,
        }
    }
}

/// Components that give a 3D camera the ink look. `near` must match the
/// camera's projection.
pub fn outlined_camera(near: f32) -> impl Bundle {
    (
        // The pass reads the main depth buffer directly.
        Camera3d {
            depth_texture_usages: (TextureUsages::RENDER_ATTACHMENT
                | TextureUsages::TEXTURE_BINDING)
                .into(),
            ..default()
        },
        NormalPrepass,
        // The pass reads single-sample prepass textures.
        Msaa::Off,
        // Keep the palette exactly as picked.
        bevy::core_pipeline::tonemapping::Tonemapping::None,
        OutlineSettings { near, ..default() },
    )
}

pub struct ToonPlugin;

impl Plugin for ToonPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "outline.wesl");
        app.add_plugins((
            ExtractComponentPlugin::<OutlineSettings>::default(),
            UniformComponentPlugin::<OutlineSettings>::default(),
        ))
        .add_systems(Update, scale_thickness);

        let Some(render_app) = app.get_sub_app_mut(RenderApp) else { return };
        // The bind group is made each frame in `outline_pass`, since the
        // prepass textures change with the window size.
        render_app
            .add_systems(RenderStartup, init_pipeline)
            .add_systems(Render, prepare_pipelines.in_set(RenderSystems::Prepare))
            .add_systems(
                Core3d,
                outline_pass
                    .in_set(Core3dSystems::PostProcess)
                    .before(bevy::core_pipeline::tonemapping::tonemapping),
            );
    }
}

/// Logical thickness, in physical pixels for this screen.
fn scale_thickness(windows: Query<&Window>, mut cams: Query<&mut OutlineSettings>) {
    let Ok(window) = windows.single() else { return };
    let scale = window.scale_factor();
    for mut s in &mut cams {
        let want = LINE_WIDTH * scale;
        if s.thickness != want {
            s.thickness = want;
        }
    }
}

#[derive(Resource)]
struct OutlinePipeline {
    layout: BindGroupLayoutDescriptor,
    shader: Handle<Shader>,
    vertex: VertexState,
    nearest: Sampler,
    /// One pipeline per main texture format.
    by_format: HashMap<TextureFormat, CachedRenderPipelineId>,
}

/// The pipeline for this view's texture format.
#[derive(Component)]
struct OutlinePipelineId(CachedRenderPipelineId);

fn init_pipeline(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    fullscreen_shader: Res<FullscreenShader>,
    render_device: Res<RenderDevice>,
) {
    let layout = BindGroupLayoutDescriptor::new(
        "outline_bind_group_layout",
        &BindGroupLayoutEntries::sequential(
            ShaderStages::FRAGMENT,
            (
                texture_2d(TextureSampleType::Float { filterable: false }),
                depth_binding(),
                texture_2d(TextureSampleType::Float { filterable: false }),
                uniform_buffer::<OutlineSettings>(true),
                sampler(SamplerBindingType::NonFiltering),
            ),
        ),
    );
    commands.insert_resource(OutlinePipeline {
        layout,
        shader: asset_server.load("embedded://phoenix_game/outline.wesl"),
        vertex: fullscreen_shader.to_vertex_state(),
        // Default filters are nearest.
        nearest: render_device.create_sampler(&SamplerDescriptor::default()),
        by_format: HashMap::default(),
    });
}

/// WebGL2 can't sample a depth texture as depth, only as a plain float
/// texture (see `bevy::core_pipeline::core_3d`).
#[cfg(target_arch = "wasm32")]
fn depth_binding() -> BindGroupLayoutEntryBuilder {
    texture_2d(TextureSampleType::Float { filterable: false })
}

#[cfg(not(target_arch = "wasm32"))]
fn depth_binding() -> BindGroupLayoutEntryBuilder {
    texture_depth_2d()
}

fn shader_defs() -> Vec<bevy::shader::ShaderDefVal> {
    if cfg!(target_arch = "wasm32") { vec!["WEBGL2".into()] } else { vec![] }
}

fn prepare_pipelines(
    mut commands: Commands,
    mut outline: ResMut<OutlinePipeline>,
    pipeline_cache: Res<PipelineCache>,
    views: Query<(Entity, &ViewTarget), With<OutlineSettings>>,
) {
    for (entity, target) in &views {
        let format = target.main_texture_format();
        let OutlinePipeline { layout, shader, vertex, by_format, .. } = &mut *outline;
        let id = *by_format.entry(format).or_insert_with(|| {
            pipeline_cache.queue_render_pipeline(RenderPipelineDescriptor {
                label: Some("outline_pipeline".into()),
                layout: vec![layout.clone()],
                vertex: vertex.clone(),
                fragment: Some(FragmentState {
                    shader: shader.clone(),
                    shader_defs: shader_defs(),
                    targets: vec![Some(ColorTargetState {
                        format,
                        blend: None,
                        write_mask: ColorWrites::ALL,
                    })],
                    ..default()
                }),
                ..default()
            })
        });
        commands.entity(entity).insert(OutlinePipelineId(id));
    }
}

fn outline_pass(
    view: ViewQuery<(
        &ViewTarget,
        &ViewDepthStencilTexture,
        &ViewPrepassTextures,
        &DynamicUniformIndex<OutlineSettings>,
        &OutlinePipelineId,
    )>,
    outline: Option<Res<OutlinePipeline>>,
    pipeline_cache: Res<PipelineCache>,
    uniforms: Res<ComponentUniforms<OutlineSettings>>,
    mut ctx: RenderContext,
) {
    let Some(outline) = outline else { return };
    let (target, depth, prepass, index, id) = view.into_inner();
    let Some(pipeline) = pipeline_cache.get_render_pipeline(id.0) else { return };
    let depth = depth.attachment.depth_stencil_views().depth_only_view();
    let (Some(depth), Some(normal)) = (depth, prepass.normal_view()) else {
        return;
    };
    let Some(settings) = uniforms.uniforms().binding() else { return };

    let post = target.post_process_write();
    let bind_group = ctx.render_device().create_bind_group(
        "outline_bind_group",
        &pipeline_cache.get_bind_group_layout(&outline.layout),
        &BindGroupEntries::sequential((post.source, depth, normal, settings, &outline.nearest)),
    );
    let mut pass = ctx.command_encoder().begin_render_pass(&RenderPassDescriptor {
        label: Some("outline_pass"),
        color_attachments: &[Some(RenderPassColorAttachment {
            view: post.destination,
            depth_slice: None,
            resolve_target: None,
            ops: Operations::default(),
        })],
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    });
    pass.set_pipeline(pipeline);
    pass.set_bind_group(0, &bind_group, &[index.index()]);
    pass.draw(0..3, 0..1);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bands_are_three_hard_steps() {
        let light = Vec3::Y;
        let mut seen: Vec<f32> = (0..=100)
            .map(|i| {
                let a = std::f32::consts::PI * i as f32 / 100.0;
                band(Vec3::new(a.cos(), a.sin(), 0.0), light)
            })
            .collect();
        seen.dedup();
        seen.sort_by(f32::total_cmp);
        seen.dedup();
        assert_eq!(seen, vec![0.62, 0.8, 1.0]);
    }

    #[test]
    fn baked_mesh_has_one_colour_per_face() {
        let mesh = bake_bands(Mesh::from(Cuboid::default()), sun());
        let Some(VertexAttributeValues::Float32x4(c)) = mesh.attribute(Mesh::ATTRIBUTE_COLOR)
        else {
            panic!("no colours")
        };
        assert!(mesh.indices().is_none());
        for face in c.chunks(3) {
            assert!(face.iter().all(|v| v == &face[0]));
        }
    }
}
