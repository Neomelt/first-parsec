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
        ));
    }
}

/// Procedural astronomically tilted Milky Way skybox material.
#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct MilkyWayMaterial {
    #[uniform(0)]
    pub params: MilkyWayUniforms,
}

#[derive(ShaderType, Debug, Clone, Copy)]
pub struct MilkyWayUniforms {
    pub intensity: f32,
    pub dust_contrast: f32,
    pub _pad0: f32,
    pub _pad1: f32,
}

impl Default for MilkyWayMaterial {
    fn default() -> Self {
        Self {
            params: MilkyWayUniforms {
                intensity: 1.0,
                dust_contrast: 0.82,
                _pad0: 0.0,
                _pad1: 0.0,
            },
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
    pub skybox_mode: f32,
    pub system_origin_x: f32,
    pub system_origin_y: f32,
    pub system_origin_z: f32,
    pub _pad0: f32,
    pub _pad1: f32,
}

impl Default for StarfieldMaterial {
    fn default() -> Self {
        Self {
            params: StarfieldUniforms {
                brightness: 1.05,
                size_scale: 1.0,
                skybox_mode: 0.0,
                system_origin_x: 0.0,
                system_origin_y: 0.0,
                system_origin_z: 0.0,
                _pad0: 0.0,
                _pad1: 0.0,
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
    /// x = hdr_intensity, y = speed, z = granulation_scale, w = unused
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

/// Additive glowing solar corona halo billboarded around 3D stars in System View.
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
