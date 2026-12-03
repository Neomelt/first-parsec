use bevy::{
    mesh::MeshVertexBufferLayoutRef,
    pbr::{MaterialPipeline, MaterialPipelineKey},
    prelude::*,
    render::render_resource::{
        AsBindGroup, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError,
    },
    shader::ShaderRef,
};

pub struct SpaceMaterialsPlugin;

impl Plugin for SpaceMaterialsPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((
            MaterialPlugin::<MilkyWayMaterial>::default(),
            MaterialPlugin::<StarfieldMaterial>::default(),
            MaterialPlugin::<PhotosphereMaterial>::default(),
            MaterialPlugin::<CoronaMaterial>::default(),
            MaterialPlugin::<TexturedPlanetMaterial>::default(),
            MaterialPlugin::<ExoplanetMaterial>::default(),
            MaterialPlugin::<PlanetRingMaterial>::default(),
            MaterialPlugin::<VacuumPlumeMaterial>::default(),
        ));
    }
}

/// Real NASA SVS 4851 (ESA Gaia DR2) 4K all-sky Milky Way panorama skybox material.
#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct MilkyWayMaterial {
    #[uniform(0)]
    pub params: MilkyWayUniforms,
    #[texture(1)]
    #[sampler(2)]
    pub sky_texture: Handle<Image>,
}

#[derive(ShaderType, Debug, Clone, Copy)]
pub struct MilkyWayUniforms {
    pub intensity: f32,
    pub contrast: f32,
    pub _pad0: f32,
    pub _pad1: f32,
}

impl MilkyWayMaterial {
    pub fn new(sky_texture: Handle<Image>) -> Self {
        Self {
            params: MilkyWayUniforms {
                intensity: 0.48,
                contrast: 1.15,
                _pad0: 0.0,
                _pad1: 0.0,
            },
            sky_texture,
        }
    }
}

impl Material for MilkyWayMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/milky_way.wesl".into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Opaque
    }

    fn enable_prepass() -> bool {
        false
    }

    fn enable_shadows() -> bool {
        false
    }

    fn specialize(
        _pipeline: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _layout: &MeshVertexBufferLayoutRef,
        _key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        descriptor.primitive.cull_mode = None;
        if let Some(ds) = descriptor.depth_stencil.as_mut() {
            ds.depth_write_enabled = Some(false);
        }
        Ok(())
    }
}

/// Single-draw-call GPU optical point-sprite material for all 119,615 real HYG stars.
#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct StarfieldMaterial {
    #[uniform(0)]
    pub params: StarfieldUniforms,
}

#[derive(ShaderType, Debug, Clone, Copy)]
pub struct StarfieldUniforms {
    pub brightness: f32,
    pub size_scale: f32,
    pub ly_to_gpu: f32,
    pub focus_ly_x: f32,
    pub focus_ly_y: f32,
    pub focus_ly_z: f32,
    pub cam_ly_x: f32,
    pub cam_ly_y: f32,
    pub cam_ly_z: f32,
    pub _pad0: f32,
    pub _pad1: f32,
    pub _pad2: f32,
}

impl Default for StarfieldMaterial {
    fn default() -> Self {
        Self {
            params: StarfieldUniforms {
                brightness: 1.05,
                size_scale: 1.0,
                ly_to_gpu: 1.0,
                focus_ly_x: 0.0,
                focus_ly_y: 0.0,
                focus_ly_z: 0.0,
                cam_ly_x: 0.0,
                cam_ly_y: 0.0,
                cam_ly_z: 14.0,
                _pad0: 0.0,
                _pad1: 0.0,
                _pad2: 0.0,
            },
        }
    }
}

impl Material for StarfieldMaterial {
    fn vertex_shader() -> ShaderRef {
        "shaders/starfield.wesl".into()
    }

    fn fragment_shader() -> ShaderRef {
        "shaders/starfield.wesl".into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Add
    }

    fn enable_prepass() -> bool {
        false
    }

    fn enable_shadows() -> bool {
        false
    }

    fn specialize(
        _pipeline: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        layout: &MeshVertexBufferLayoutRef,
        _key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        let vertex_layout = layout.0.get_layout(&[
            Mesh::ATTRIBUTE_POSITION.at_shader_location(0),
            Mesh::ATTRIBUTE_NORMAL.at_shader_location(1),
            Mesh::ATTRIBUTE_UV_0.at_shader_location(2),
            Mesh::ATTRIBUTE_COLOR.at_shader_location(3),
        ])?;
        descriptor.vertex.buffers = vec![vertex_layout];
        descriptor.primitive.cull_mode = None;
        if let Some(ds) = descriptor.depth_stencil.as_mut() {
            ds.depth_write_enabled = Some(false);
        }
        Ok(())
    }
}

/// Animated boiling convective stellar photosphere with Eddington limb darkening.
#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct PhotosphereMaterial {
    #[uniform(0)]
    pub uniforms: PhotosphereUniforms,
}

#[derive(ShaderType, Debug, Clone, Copy)]
pub struct PhotosphereUniforms {
    pub core_color: Vec4,
    pub edge_color: Vec4,
    pub params: Vec4,
}

impl Material for PhotosphereMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/photosphere.wesl".into()
    }

    fn enable_shadows() -> bool {
        false
    }
}

/// Additive glowing solar corona halo billboarded around 3D stars.
#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct CoronaMaterial {
    #[uniform(0)]
    pub uniforms: CoronaUniforms,
}

#[derive(ShaderType, Debug, Clone, Copy)]
pub struct CoronaUniforms {
    pub color: Vec4,
    pub params: Vec4,
}

impl Material for CoronaMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/corona.wesl".into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Add
    }

    fn enable_prepass() -> bool {
        false
    }

    fn enable_shadows() -> bool {
        false
    }

    fn specialize(
        _pipeline: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _layout: &MeshVertexBufferLayoutRef,
        _key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        descriptor.primitive.cull_mode = None;
        if let Some(ds) = descriptor.depth_stencil.as_mut() {
            ds.depth_write_enabled = Some(false);
        }
        Ok(())
    }
}

/// Real NASA/SolarSystemScope textured planet with Rayleigh atmosphere, clouds, ocean glint & night lights.
#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct TexturedPlanetMaterial {
    #[uniform(0)]
    pub uniforms: TexturedPlanetUniforms,
    #[texture(1)]
    #[sampler(2)]
    pub day_texture: Handle<Image>,
    #[texture(3)]
    #[sampler(4)]
    pub night_texture: Handle<Image>,
    #[texture(5)]
    #[sampler(6)]
    pub cloud_texture: Handle<Image>,
}

#[derive(ShaderType, Debug, Clone, Copy)]
pub struct TexturedPlanetUniforms {
    pub sun_dir: Vec4,
    pub sun_color: Vec4,
    pub atmo_color: Vec4,
    pub flags: Vec4,
}

impl Material for TexturedPlanetMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/planet_textured.wesl".into()
    }

    fn enable_shadows() -> bool {
        false
    }
}

/// Procedural 3D exoplanet material (oceanic, cratered/volcanic, banded gas giant, frozen ice world).
#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct ExoplanetMaterial {
    #[uniform(0)]
    pub uniforms: ExoplanetUniforms,
}

#[derive(ShaderType, Debug, Clone, Copy)]
pub struct ExoplanetUniforms {
    pub sun_dir: Vec4,
    pub sun_color: Vec4,
    pub primary_color: Vec4,
    pub secondary_color: Vec4,
    pub atmo_color: Vec4,
}

impl Material for ExoplanetMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/planet_procedural.wesl".into()
    }

    fn enable_shadows() -> bool {
        false
    }
}

/// Translucent planetary ring (Saturn Cassini division, Uranus, AEgir) with live cylindrical planet shadow!
#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct PlanetRingMaterial {
    #[uniform(0)]
    pub uniforms: RingUniforms,
    #[texture(1)]
    #[sampler(2)]
    pub ring_texture: Handle<Image>,
}

#[derive(ShaderType, Debug, Clone, Copy)]
pub struct RingUniforms {
    pub sun_dir: Vec4,
    pub planet_sphere: Vec4,
    pub tint: Vec4,
}

impl Material for PlanetRingMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/planet_ring.wesl".into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Blend
    }

    fn enable_shadows() -> bool {
        false
    }

    fn specialize(
        _pipeline: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _layout: &MeshVertexBufferLayoutRef,
        _key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        descriptor.primitive.cull_mode = None;
        Ok(())
    }
}

/// Additive vacuum-expanded nuclear thermal hydrogen plasma exhaust plume.
#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct VacuumPlumeMaterial {
    #[uniform(0)]
    pub uniforms: VacuumPlumeUniforms,
}

#[derive(ShaderType, Debug, Clone, Copy)]
pub struct VacuumPlumeUniforms {
    pub params: Vec4,
    pub core_color: Vec4,
    pub outer_color: Vec4,
}

impl Material for VacuumPlumeMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/plume.wesl".into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Add
    }

    fn enable_prepass() -> bool {
        false
    }

    fn enable_shadows() -> bool {
        false
    }

    fn specialize(
        _pipeline: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _layout: &MeshVertexBufferLayoutRef,
        _key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        descriptor.primitive.cull_mode = None;
        if let Some(ds) = descriptor.depth_stencil.as_mut() {
            ds.depth_write_enabled = Some(false);
        }
        Ok(())
    }
}
