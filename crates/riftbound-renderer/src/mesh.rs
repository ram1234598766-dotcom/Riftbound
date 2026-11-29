//! CPU mesh descriptions and their GPU vertex/index-buffer representation.

use riftbound_core::{
    VehicleSurface, terrain_height, terrain_surface, world_road_sample, world_terrain_sample,
};
use wgpu::util::DeviceExt;

const WORLD_TERRAIN_SKIRT_DEPTH: f32 = 12.0;

/// One position-and-color vertex in the renderer's standard mesh format.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MeshVertex {
    pub position: [f32; 3],
    pub color: [f32; 3],
}

impl MeshVertex {
    const ATTRIBUTES: [wgpu::VertexAttribute; 2] =
        wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3];

    /// Describes the vertex layout consumed by the standard mesh pipeline.
    #[must_use]
    pub const fn layout() -> wgpu::VertexBufferLayout<'static> {
        wgpu::VertexBufferLayout {
            array_stride: 24,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &Self::ATTRIBUTES,
        }
    }
}

/// GPU-resident indexed triangle mesh.
pub struct Mesh {
    vertex_buffer: wgpu::Buffer,
    index_buffer: wgpu::Buffer,
    index_count: u32,
}

impl Mesh {
    /// Uploads vertex and 16-bit index data to GPU buffers.
    ///
    /// Returns None for empty data, out-of-range indices, or counts that cannot fit a draw call.
    #[must_use]
    pub fn from_data(
        device: &wgpu::Device,
        vertices: &[MeshVertex],
        indices: &[u16],
        label: &str,
    ) -> Option<Self> {
        if vertices.is_empty() || !valid_index_data(vertices.len(), indices) {
            return None;
        }
        let index_count = u32::try_from(indices.len()).ok()?;
        let mut vertex_bytes = Vec::with_capacity(vertices.len() * 24);
        for vertex in vertices {
            for component in vertex.position.iter().chain(vertex.color.iter()) {
                vertex_bytes.extend_from_slice(&component.to_ne_bytes());
            }
        }
        let index_bytes: Vec<u8> = indices
            .iter()
            .flat_map(|index| index.to_ne_bytes())
            .collect();
        let vertex_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some(label),
            contents: &vertex_bytes,
            usage: wgpu::BufferUsages::VERTEX,
        });
        let index_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("riftbound-mesh-indices"),
            contents: &index_bytes,
            usage: wgpu::BufferUsages::INDEX,
        });
        Some(Self {
            vertex_buffer,
            index_buffer,
            index_count,
        })
    }

    /// Creates the renderer's starter cube with shared face-corner vertices.
    #[must_use]
    pub fn cube(device: &wgpu::Device) -> Option<Self> {
        let (vertices, indices) = cube_data();
        Self::from_data(device, &vertices, &indices, "riftbound-cube-mesh")
    }

    /// Creates a compact cube LOD with shared corner vertices.
    #[must_use]
    pub fn cube_lod(device: &wgpu::Device) -> Option<Self> {
        let (vertices, indices) = cube_lod_data();
        Self::from_data(device, &vertices, &indices, "riftbound-cube-lod-mesh")
    }

    /// Creates a low-poly pyramid mesh with a square base and four triangular sides.
    #[must_use]
    pub fn pyramid(device: &wgpu::Device) -> Option<Self> {
        let (vertices, indices) = pyramid_data();
        Self::from_data(device, &vertices, &indices, "riftbound-pyramid-mesh")
    }

    /// Creates a joined low-poly tree with trunk and layered evergreen crown.
    #[must_use]
    pub fn environment_tree(device: &wgpu::Device) -> Option<Self> {
        let (vertices, indices) = environment_tree_data();
        Self::from_data(
            device,
            &vertices,
            &indices,
            "riftbound-environment-tree-mesh",
        )
    }

    /// Creates an irregular faceted boulder from joined low-poly rock forms.
    #[must_use]
    pub fn environment_boulder(device: &wgpu::Device) -> Option<Self> {
        let (vertices, indices) = environment_boulder_data();
        Self::from_data(
            device,
            &vertices,
            &indices,
            "riftbound-environment-boulder-mesh",
        )
    }

    /// Creates a compact three-lobed shrub mesh for dry and muddy biomes.
    #[must_use]
    pub fn environment_shrub(device: &wgpu::Device) -> Option<Self> {
        let (vertices, indices) = environment_shrub_data();
        Self::from_data(
            device,
            &vertices,
            &indices,
            "riftbound-environment-shrub-mesh",
        )
    }

    /// Creates a tiny faceted particle for wheel-surface effects.
    #[must_use]
    pub fn vehicle_particle(device: &wgpu::Device) -> Option<Self> {
        let (vertices, indices) = vehicle_particle_data();
        Self::from_data(
            device,
            &vertices,
            &indices,
            "riftbound-vehicle-particle-mesh",
        )
    }

    /// Creates a joined low-poly vehicle body with cabin, bumpers and lights.
    #[must_use]
    pub fn vehicle_body(device: &wgpu::Device) -> Option<Self> {
        let (vertices, indices) = vehicle_body_data();
        Self::from_data(device, &vertices, &indices, "riftbound-vehicle-body-mesh")
    }

    /// Creates a faceted tire with a contrasting inset hub.
    #[must_use]
    pub fn vehicle_wheel(device: &wgpu::Device) -> Option<Self> {
        let (vertices, indices) = vehicle_wheel_data();
        Self::from_data(device, &vertices, &indices, "riftbound-vehicle-wheel-mesh")
    }

    /// Creates a smooth, low-poly ellipsoid surface for rounded character armor and limbs.
    #[must_use]
    pub fn character(device: &wgpu::Device) -> Option<Self> {
        let (vertices, indices) = character_data();
        Self::from_data(
            device,
            &vertices,
            &indices,
            "riftbound-character-ellipsoid-mesh",
        )
    }

    /// Creates a faceted octahedral crystal mesh with alternating cyan facets.
    #[must_use]
    pub fn crystal(device: &wgpu::Device) -> Option<Self> {
        let (vertices, indices) = crystal_data();
        Self::from_data(device, &vertices, &indices, "riftbound-crystal-mesh")
    }

    /// Creates one of four detailed terrain quadrants sampled in shared world space.
    #[must_use]
    pub fn terrain_chunk(device: &wgpu::Device, chunk_x: u8, chunk_z: u8) -> Option<Self> {
        let (vertices, indices) = terrain_chunk_data(chunk_x, chunk_z, 9)?;
        Self::from_data(device, &vertices, &indices, "riftbound-terrain-chunk-mesh")
    }

    /// Creates a simplified terrain quadrant with matching outer-edge samples.
    #[must_use]
    pub fn terrain_chunk_lod(device: &wgpu::Device, chunk_x: u8, chunk_z: u8) -> Option<Self> {
        let (vertices, indices) = terrain_chunk_data(chunk_x, chunk_z, 5)?;
        Self::from_data(
            device,
            &vertices,
            &indices,
            "riftbound-terrain-chunk-lod-mesh",
        )
    }

    /// Creates a detailed world-scale chunk from deterministic absolute coordinates.
    ///
    /// Chunks are 64 world units wide. Adjacent chunks sample identical border coordinates.
    #[must_use]
    pub fn world_terrain_chunk(device: &wgpu::Device, chunk_x: i32, chunk_z: i32) -> Option<Self> {
        let (vertices, indices) = world_terrain_chunk_data(chunk_x, chunk_z, 33)?;
        Self::from_data(
            device,
            &vertices,
            &indices,
            "riftbound-world-terrain-chunk-mesh",
        )
    }

    /// Creates a compact 5x5 world chunk for distant terrain.
    #[must_use]
    pub fn world_terrain_chunk_lod(
        device: &wgpu::Device,
        chunk_x: i32,
        chunk_z: i32,
    ) -> Option<Self> {
        let (vertices, indices) = world_terrain_chunk_data(chunk_x, chunk_z, 17)?;
        Self::from_data(
            device,
            &vertices,
            &indices,
            "riftbound-world-terrain-chunk-lod-mesh",
        )
    }

    /// Returns the GPU vertex buffer.
    #[must_use]
    pub const fn vertex_buffer(&self) -> &wgpu::Buffer {
        &self.vertex_buffer
    }

    /// Returns the GPU index buffer.
    #[must_use]
    pub const fn index_buffer(&self) -> &wgpu::Buffer {
        &self.index_buffer
    }

    /// Returns the number of indices in this mesh.
    #[must_use]
    pub const fn index_count(&self) -> u32 {
        self.index_count
    }
}

fn character_data() -> (Vec<MeshVertex>, Vec<u16>) {
    const LATITUDE_SEGMENTS: usize = 12;
    const LONGITUDE_SEGMENTS: usize = 16;
    let mut vertices = Vec::with_capacity((LATITUDE_SEGMENTS + 1) * (LONGITUDE_SEGMENTS + 1));
    let mut indices = Vec::with_capacity(LATITUDE_SEGMENTS * LONGITUDE_SEGMENTS * 6);

    for latitude in 0..=LATITUDE_SEGMENTS {
        let theta = std::f32::consts::PI
            * f32::from(u8::try_from(latitude).expect("latitude segment fits in u8"))
            / f32::from(
                u8::try_from(LATITUDE_SEGMENTS).expect("latitude segment count fits in u8"),
            );
        let ring = theta.sin();
        let y = theta.cos();
        for longitude in 0..=LONGITUDE_SEGMENTS {
            let phi = std::f32::consts::TAU
                * f32::from(u8::try_from(longitude).expect("longitude segment fits in u8"))
                / f32::from(
                    u8::try_from(LONGITUDE_SEGMENTS).expect("longitude segment count fits in u8"),
                );
            let shade = 0.88 + 0.12 * y.max(0.0);
            vertices.push(MeshVertex {
                position: [ring * phi.cos(), y, ring * phi.sin()],
                color: [0.76 * shade, 0.82 * shade, 0.90 * shade],
            });
        }
    }

    let stride = LONGITUDE_SEGMENTS + 1;
    for latitude in 0..LATITUDE_SEGMENTS {
        for longitude in 0..LONGITUDE_SEGMENTS {
            let top = latitude * stride + longitude;
            let bottom = top + stride;
            let a = u16::try_from(top).expect("character mesh vertex count fits u16");
            let b = u16::try_from(bottom).expect("character mesh vertex count fits u16");
            let c = u16::try_from(top + 1).expect("character mesh vertex count fits u16");
            let d = u16::try_from(bottom + 1).expect("character mesh vertex count fits u16");
            indices.extend_from_slice(&[a, c, b, c, d, b]);
        }
    }
    (vertices, indices)
}

fn valid_index_data(vertex_count: usize, indices: &[u16]) -> bool {
    !indices.is_empty()
        && indices.len().is_multiple_of(3)
        && indices
            .iter()
            .all(|index| usize::from(*index) < vertex_count)
}

fn cube_lod_data() -> (Vec<MeshVertex>, Vec<u16>) {
    let color = [0.12, 0.48, 0.82];
    let vertices = vec![
        MeshVertex {
            position: [-1.0, -1.0, -1.0],
            color,
        },
        MeshVertex {
            position: [1.0, -1.0, -1.0],
            color,
        },
        MeshVertex {
            position: [1.0, 1.0, -1.0],
            color,
        },
        MeshVertex {
            position: [-1.0, 1.0, -1.0],
            color,
        },
        MeshVertex {
            position: [-1.0, -1.0, 1.0],
            color,
        },
        MeshVertex {
            position: [1.0, -1.0, 1.0],
            color,
        },
        MeshVertex {
            position: [1.0, 1.0, 1.0],
            color,
        },
        MeshVertex {
            position: [-1.0, 1.0, 1.0],
            color,
        },
    ];
    let indices = vec![
        4, 5, 6, 4, 6, 7, 1, 0, 3, 1, 3, 2, 5, 1, 2, 5, 2, 6, 0, 4, 7, 0, 7, 3, 7, 6, 2, 7, 2, 3,
        0, 1, 5, 0, 5, 4,
    ];
    (vertices, indices)
}

fn pyramid_data() -> (Vec<MeshVertex>, Vec<u16>) {
    let vertices = vec![
        MeshVertex {
            position: [-1.0, -1.0, -1.0],
            color: [0.08, 0.30, 0.82],
        },
        MeshVertex {
            position: [1.0, -1.0, -1.0],
            color: [0.08, 0.30, 0.82],
        },
        MeshVertex {
            position: [1.0, -1.0, 1.0],
            color: [0.08, 0.30, 0.82],
        },
        MeshVertex {
            position: [-1.0, -1.0, 1.0],
            color: [0.08, 0.30, 0.82],
        },
        MeshVertex {
            position: [0.0, 1.0, 0.0],
            color: [0.62, 0.22, 1.0],
        },
    ];
    let indices = vec![0, 2, 1, 0, 3, 2, 0, 1, 4, 1, 2, 4, 2, 3, 4, 3, 0, 4];
    (vertices, indices)
}

fn crystal_data() -> (Vec<MeshVertex>, Vec<u16>) {
    let vertices = vec![
        MeshVertex {
            position: [0.0, 1.0, 0.0],
            color: [0.18, 0.92, 1.0],
        },
        MeshVertex {
            position: [0.0, -1.0, 0.0],
            color: [0.08, 0.35, 0.88],
        },
        MeshVertex {
            position: [1.0, 0.0, 0.0],
            color: [0.22, 0.72, 1.0],
        },
        MeshVertex {
            position: [0.0, 0.0, 1.0],
            color: [0.12, 0.58, 0.96],
        },
        MeshVertex {
            position: [-1.0, 0.0, 0.0],
            color: [0.32, 0.86, 1.0],
        },
        MeshVertex {
            position: [0.0, 0.0, -1.0],
            color: [0.10, 0.48, 0.90],
        },
    ];
    let indices = vec![
        0, 2, 3, 0, 3, 4, 0, 4, 5, 0, 5, 2, 1, 3, 2, 1, 4, 3, 1, 5, 4, 1, 2, 5,
    ];
    (vertices, indices)
}

fn append_environment_part(
    vertices: &mut Vec<MeshVertex>,
    indices: &mut Vec<u16>,
    source: (Vec<MeshVertex>, Vec<u16>),
    scale: [f32; 3],
    offset: [f32; 3],
    color: [f32; 3],
) {
    let base = u16::try_from(vertices.len()).expect("environment mesh vertex offset fits u16");
    for vertex in source.0 {
        vertices.push(MeshVertex {
            position: [
                vertex.position[0] * scale[0] + offset[0],
                vertex.position[1] * scale[1] + offset[1],
                vertex.position[2] * scale[2] + offset[2],
            ],
            color,
        });
    }
    indices.extend(source.1.into_iter().map(|index| base + index));
}

fn environment_tree_data() -> (Vec<MeshVertex>, Vec<u16>) {
    let mut vertices = Vec::with_capacity(48);
    let mut indices = Vec::with_capacity(108);
    append_environment_part(
        &mut vertices,
        &mut indices,
        cube_data(),
        [0.16, 0.72, 0.16],
        [0.0, -0.28, 0.0],
        [0.34, 0.20, 0.10],
    );
    append_environment_part(
        &mut vertices,
        &mut indices,
        pyramid_data(),
        [0.82, 0.78, 0.82],
        [0.0, 0.58, 0.0],
        [0.12, 0.42, 0.22],
    );
    append_environment_part(
        &mut vertices,
        &mut indices,
        pyramid_data(),
        [0.58, 0.62, 0.58],
        [0.0, 1.12, 0.0],
        [0.18, 0.58, 0.30],
    );
    (vertices, indices)
}

fn environment_boulder_data() -> (Vec<MeshVertex>, Vec<u16>) {
    let mut vertices = Vec::with_capacity(32);
    let mut indices = Vec::with_capacity(60);
    append_environment_part(
        &mut vertices,
        &mut indices,
        pyramid_data(),
        [0.92, 0.68, 0.78],
        [0.0, 0.0, 0.0],
        [0.38, 0.41, 0.45],
    );
    append_environment_part(
        &mut vertices,
        &mut indices,
        crystal_data(),
        [0.52, 0.42, 0.48],
        [0.32, 0.08, -0.18],
        [0.49, 0.52, 0.56],
    );
    (vertices, indices)
}

fn environment_shrub_data() -> (Vec<MeshVertex>, Vec<u16>) {
    let mut vertices = Vec::with_capacity(72);
    let mut indices = Vec::with_capacity(108);
    append_environment_part(
        &mut vertices,
        &mut indices,
        cube_data(),
        [0.62, 0.34, 0.52],
        [-0.42, 0.0, 0.0],
        [0.40, 0.34, 0.16],
    );
    append_environment_part(
        &mut vertices,
        &mut indices,
        cube_data(),
        [0.58, 0.42, 0.58],
        [0.34, 0.08, 0.04],
        [0.48, 0.40, 0.18],
    );
    append_environment_part(
        &mut vertices,
        &mut indices,
        pyramid_data(),
        [0.42, 0.50, 0.42],
        [0.0, 0.18, -0.28],
        [0.56, 0.48, 0.22],
    );
    (vertices, indices)
}

fn vehicle_particle_data() -> (Vec<MeshVertex>, Vec<u16>) {
    let color = [0.58, 0.52, 0.43];
    let positions = [
        [0.0, 0.55, 0.0],
        [0.0, -0.45, 0.0],
        [-0.48, 0.0, 0.0],
        [0.48, 0.0, 0.0],
        [0.0, 0.0, -0.48],
        [0.0, 0.0, 0.48],
    ];
    let vertices = positions
        .into_iter()
        .map(|position| MeshVertex { position, color })
        .collect();
    let indices = vec![
        0, 2, 4, 0, 4, 3, 0, 3, 5, 0, 5, 2, 1, 4, 2, 1, 3, 4, 1, 5, 3, 1, 2, 5,
    ];
    (vertices, indices)
}

fn vehicle_body_data() -> (Vec<MeshVertex>, Vec<u16>) {
    let mut vertices = Vec::with_capacity(144);
    let mut indices = Vec::with_capacity(216);
    let parts = [
        // Reinforced lower chassis.
        ([1.82, 0.42, 3.35], [0.0, -0.02, 0.0], [0.055, 0.16, 0.24]),
        // Long front hood and rear deck.
        ([1.72, 0.34, 1.08], [0.0, 0.34, -1.05], [0.07, 0.30, 0.42]),
        ([1.62, 0.30, 0.72], [0.0, 0.30, 1.20], [0.06, 0.24, 0.34]),
        // Raised cabin and roof.
        ([1.38, 0.76, 1.48], [0.0, 0.70, 0.22], [0.10, 0.38, 0.50]),
        ([1.28, 0.12, 1.02], [0.0, 1.13, 0.20], [0.16, 0.46, 0.56]),
        // Front and rear bumpers.
        ([1.92, 0.18, 0.20], [0.0, -0.10, -1.70], [0.32, 0.36, 0.40]),
        ([1.92, 0.18, 0.20], [0.0, -0.10, 1.70], [0.32, 0.36, 0.40]),
        // Front lamps and rear signal clusters.
        ([0.34, 0.16, 0.08], [-0.58, 0.22, -1.61], [0.95, 0.82, 0.52]),
        ([0.34, 0.16, 0.08], [0.58, 0.22, -1.61], [0.95, 0.82, 0.52]),
        ([0.26, 0.13, 0.08], [-0.60, 0.20, 1.61], [0.82, 0.12, 0.10]),
        ([0.26, 0.13, 0.08], [0.60, 0.20, 1.61], [0.82, 0.12, 0.10]),
    ];
    for (scale, offset, color) in parts {
        append_environment_part(
            &mut vertices,
            &mut indices,
            cube_data(),
            scale,
            offset,
            color,
        );
    }

    // Reinforced wheel arches sit just inside the tire sidewalls. Each arch is
    // one joined low-poly strip, keeping the vehicle at its existing draw count.
    for x in [-0.96, 0.96] {
        for center_z in [-0.95, 0.95] {
            append_vehicle_wheel_arch(
                &mut vertices,
                &mut indices,
                x,
                center_z,
                -0.28,
                0.62,
                0.48,
                8,
            );
        }
    }

    // Low-profile skid plate and longitudinal protection rails.
    append_environment_part(
        &mut vertices,
        &mut indices,
        cube_data(),
        [1.42, 0.10, 2.52],
        [0.0, -0.30, 0.0],
        [0.12, 0.16, 0.20],
    );
    for x in [-0.78, 0.78] {
        append_environment_part(
            &mut vertices,
            &mut indices,
            cube_data(),
            [0.12, 0.12, 2.78],
            [x, -0.24, 0.0],
            [0.28, 0.32, 0.36],
        );
    }

    (vertices, indices)
}

#[allow(clippy::too_many_arguments)]
fn append_vehicle_wheel_arch(
    vertices: &mut Vec<MeshVertex>,
    indices: &mut Vec<u16>,
    x: f32,
    center_z: f32,
    center_y: f32,
    outer_radius: f32,
    inner_radius: f32,
    segments: u16,
) {
    let base = u16::try_from(vertices.len()).expect("vehicle arch vertex offset fits u16");
    let side_offset = if x.is_sign_negative() { -0.035 } else { 0.035 };
    let arch_color = [0.16, 0.22, 0.28];

    for side in [x - side_offset, x + side_offset] {
        for segment in 0..=segments {
            let angle = std::f32::consts::PI * f32::from(segment) / f32::from(segments);
            let sin = angle.sin();
            let cos = angle.cos();
            for radius in [outer_radius, inner_radius] {
                vertices.push(MeshVertex {
                    position: [side, center_y + radius * sin, center_z + radius * cos],
                    color: arch_color,
                });
            }
        }
    }

    let row = (segments + 1) * 2;
    for side_base in [base, base + row] {
        for segment in 0..segments {
            let start = side_base + segment * 2;
            indices.extend_from_slice(&[
                start,
                start + 1,
                start + 2,
                start + 1,
                start + 3,
                start + 2,
            ]);
        }
    }
    for segment in 0..segments {
        let start = base + segment * 2;
        let far = base + row + segment * 2;
        indices.extend_from_slice(&[start, far, start + 2, start + 2, far, far + 2]);
    }
}

fn append_wheel_ring(
    vertices: &mut Vec<MeshVertex>,
    indices: &mut Vec<u16>,
    radius: f32,
    half_width: f32,
    color: [f32; 3],
    segments: u16,
) {
    let base = u16::try_from(vertices.len()).expect("wheel mesh vertex offset fits u16");
    for side in 0..2 {
        let y = if side == 0 { -half_width } else { half_width };
        for segment in 0..segments {
            let angle = std::f32::consts::TAU * f32::from(segment) / f32::from(segments);
            vertices.push(MeshVertex {
                position: [radius * angle.cos(), y, radius * angle.sin()],
                color,
            });
        }
    }
    for segment in 0..segments {
        let next = (segment + 1) % segments;
        let a = base + segment;
        let b = base + next;
        let c = base + segments + next;
        let d = base + segments + segment;
        indices.extend_from_slice(&[a, b, c, a, c, d]);
        indices.extend_from_slice(&[base + segments * 2, d, c]);
        indices.extend_from_slice(&[base + segments * 2 + 1, b, a]);
    }
    vertices.push(MeshVertex {
        position: [0.0, -half_width, 0.0],
        color,
    });
    vertices.push(MeshVertex {
        position: [0.0, half_width, 0.0],
        color,
    });
}

fn vehicle_wheel_data() -> (Vec<MeshVertex>, Vec<u16>) {
    let mut vertices = Vec::with_capacity(44);
    let mut indices = Vec::with_capacity(120);
    append_wheel_ring(
        &mut vertices,
        &mut indices,
        0.5,
        0.24,
        [0.035, 0.045, 0.055],
        12,
    );
    append_wheel_ring(
        &mut vertices,
        &mut indices,
        0.27,
        0.255,
        [0.58, 0.62, 0.66],
        12,
    );
    (vertices, indices)
}

fn terrain_surface_color(surface: VehicleSurface) -> [f32; 3] {
    match surface {
        VehicleSurface::Asphalt => [0.075, 0.085, 0.095],
        VehicleSurface::Gravel => [0.20, 0.31, 0.18],
        VehicleSurface::Mud => [0.25, 0.14, 0.085],
        VehicleSurface::Sand => [0.62, 0.48, 0.28],
        VehicleSurface::Snow => [0.66, 0.76, 0.86],
        VehicleSurface::Rock => [0.39, 0.32, 0.23],
    }
}

/// Returns a soft directional-light factor from the shared world height field.
#[cfg(test)]
fn terrain_light_factor(world_x: f32, world_z: f32) -> f32 {
    let center_height = world_terrain_sample(world_x, world_z).height;
    terrain_light_factor_with_center(world_x, world_z, center_height)
}

/// Computes directional lighting while reusing the vertex's already sampled height.
/// This saves one terrain-field evaluation for every generated terrain vertex.
fn terrain_light_factor_with_center(world_x: f32, world_z: f32, center_height: f32) -> f32 {
    const SAMPLE_STEP: f32 = 2.0;
    const LIGHT: [f32; 3] = [-0.424_264_07, 0.848_528_15, -0.316_227_76];
    if !center_height.is_finite() {
        return 0.82;
    }
    let left = world_terrain_sample(world_x - SAMPLE_STEP, world_z).height;
    let right = world_terrain_sample(world_x + SAMPLE_STEP, world_z).height;
    let back = world_terrain_sample(world_x, world_z - SAMPLE_STEP).height;
    let front = world_terrain_sample(world_x, world_z + SAMPLE_STEP).height;
    if ![left, right, back, front]
        .iter()
        .all(|height| height.is_finite())
    {
        return 0.82;
    }
    let normal = [left - right, SAMPLE_STEP * 2.0, back - front];
    let length = (normal[0] * normal[0] + normal[1] * normal[1] + normal[2] * normal[2]).sqrt();
    if !length.is_finite() || length <= f32::EPSILON {
        return 0.82;
    }
    let diffuse =
        ((normal[0] * LIGHT[0] + normal[1] * LIGHT[1] + normal[2] * LIGHT[2]) / length).max(0.0);
    (0.72 + diffuse * 0.28).clamp(0.72, 1.0)
}

/// Adds stable surface variation and blends biome colours across broad boundary zones.
fn terrain_color_at(surface: VehicleSurface, world_x: f32, world_z: f32) -> [f32; 3] {
    // Two inexpensive, deterministic value-noise scales create broad natural
    // variation without allocating textures or introducing chunk-edge seams.
    let broad = terrain_detail_noise(world_x, world_z, 18.0);
    let fine = terrain_detail_noise(world_x, world_z, 4.5);
    let variation = (broad - 0.5) * 0.042 + (fine - 0.5) * 0.018;

    // Gameplay surfaces remain discrete for vehicle handling; only their rendered
    // colours blend over 96 world units to avoid hard visual biome borders.
    let gravel = terrain_surface_color(VehicleSurface::Gravel);
    let base = match surface {
        VehicleSurface::Sand => blend_terrain_color(
            gravel,
            terrain_surface_color(VehicleSurface::Sand),
            smooth_terrain_blend((world_x - 650.0) / 96.0),
        ),
        VehicleSurface::Mud => blend_terrain_color(
            gravel,
            terrain_surface_color(VehicleSurface::Mud),
            smooth_terrain_blend((-world_x - 650.0) / 96.0),
        ),
        VehicleSurface::Snow => blend_terrain_color(
            gravel,
            terrain_surface_color(VehicleSurface::Snow),
            smooth_terrain_blend((-world_z - 650.0) / 96.0),
        ),
        _ => terrain_surface_color(surface),
    };
    [
        (base[0] + variation).clamp(0.0, 1.0),
        (base[1] + variation * 0.72).clamp(0.0, 1.0),
        (base[2] + variation * 0.42).clamp(0.0, 1.0),
    ]
}

fn terrain_lattice_noise(x: i32, z: i32) -> f32 {
    let mut hash = (x as u32).wrapping_mul(0x9E37_79B9) ^ (z as u32).wrapping_mul(0x85EB_CA6B);
    hash ^= hash >> 16;
    hash = hash.wrapping_mul(0x7FEB_352D);
    hash ^= hash >> 15;
    (hash & 0xFFFF) as f32 / 65_535.0
}

/// Smooth, allocation-free value noise in absolute world coordinates.
fn terrain_detail_noise(world_x: f32, world_z: f32, scale: f32) -> f32 {
    if !world_x.is_finite() || !world_z.is_finite() || !scale.is_finite() || scale <= 0.0 {
        return 0.5;
    }
    let grid_x = world_x / scale;
    let grid_z = world_z / scale;
    let cell_x = grid_x.floor();
    let cell_z = grid_z.floor();
    if cell_x < i32::MIN as f32
        || cell_x >= i32::MAX as f32
        || cell_z < i32::MIN as f32
        || cell_z >= i32::MAX as f32
    {
        return 0.5;
    }
    let x = cell_x as i32;
    let z = cell_z as i32;
    let tx = smooth_terrain_blend(grid_x - cell_x);
    let tz = smooth_terrain_blend(grid_z - cell_z);
    let near = terrain_lerp(
        terrain_lattice_noise(x, z),
        terrain_lattice_noise(x + 1, z),
        tx,
    );
    let far = terrain_lerp(
        terrain_lattice_noise(x, z + 1),
        terrain_lattice_noise(x + 1, z + 1),
        tx,
    );
    terrain_lerp(near, far, tz)
}

fn terrain_lerp(start: f32, end: f32, amount: f32) -> f32 {
    start + (end - start) * amount
}

fn blend_terrain_color(start: [f32; 3], end: [f32; 3], amount: f32) -> [f32; 3] {
    [
        start[0] + (end[0] - start[0]) * amount,
        start[1] + (end[1] - start[1]) * amount,
        start[2] + (end[2] - start[2]) * amount,
    ]
}

fn smooth_terrain_blend(value: f32) -> f32 {
    let value = value.clamp(0.0, 1.0);
    value * value * (3.0 - 2.0 * value)
}

fn terrain_chunk_data(
    chunk_x: u8,
    chunk_z: u8,
    side: usize,
) -> Option<(Vec<MeshVertex>, Vec<u16>)> {
    if !(2..=9).contains(&side) || (8 % (side - 1)) != 0 {
        return None;
    }
    let cells_per_chunk = side - 1;
    let chunk_x = usize::from(chunk_x);
    let chunk_z = usize::from(chunk_z);
    if chunk_x >= 2 || chunk_z >= 2 {
        return None;
    }
    let mut vertices = Vec::with_capacity(side * side);
    let mut indices = Vec::with_capacity(cells_per_chunk * cells_per_chunk * 6);
    for z in 0..side {
        for x in 0..side {
            let global_x = chunk_x * 8 + x * (8 / cells_per_chunk);
            let global_z = chunk_z * 8 + z * (8 / cells_per_chunk);
            let world_x = -10.0
                + f32::from(u8::try_from(global_x).expect("terrain x coordinate fits u8")) * 1.25;
            let world_z = -10.0
                + f32::from(u8::try_from(global_z).expect("terrain z coordinate fits u8")) * 1.25;
            let local_x = f32::from(u8::try_from(x).expect("terrain x fits u8")) / 4.0 - 1.0;
            let local_z = f32::from(u8::try_from(z).expect("terrain z fits u8")) / 4.0 - 1.0;
            let variation = f32::from(
                u8::try_from((global_x * 13 + global_z * 7) % 5)
                    .expect("terrain variation fits u8"),
            ) * 0.012;
            let height = terrain_height(world_x, world_z);
            let elevation_tint = height.max(0.0) * 0.22;
            let base_color = terrain_color_at(terrain_surface(world_x, world_z), world_x, world_z);
            vertices.push(MeshVertex {
                position: [local_x, height, local_z],
                color: [
                    (base_color[0] + variation + elevation_tint).min(1.0),
                    (base_color[1] + variation + elevation_tint).min(1.0),
                    (base_color[2] + variation * 1.5 + elevation_tint).min(1.0),
                ],
            });
        }
    }
    for z in 0..cells_per_chunk {
        for x in 0..cells_per_chunk {
            let top_left = u16::try_from(z * side + x).expect("terrain vertex index fits u16");
            let top_right = top_left + 1;
            let bottom_left = top_left + u16::try_from(side).expect("terrain side fits u16");
            let bottom_right = bottom_left + 1;
            indices.extend_from_slice(&[
                top_left,
                bottom_left,
                top_right,
                top_right,
                bottom_left,
                bottom_right,
            ]);
        }
    }
    Some((vertices, indices))
}

/// Generates a world chunk in local mesh space from stable absolute terrain samples.
fn world_terrain_chunk_data(
    chunk_x: i32,
    chunk_z: i32,
    side: usize,
) -> Option<(Vec<MeshVertex>, Vec<u16>)> {
    if ![5, 9, 17, 33].contains(&side) {
        return None;
    }
    // Keep world coordinates inside the sampler's documented precision range.
    let chunk_x = i16::try_from(chunk_x).ok()?;
    let chunk_z = i16::try_from(chunk_z).ok()?;
    let origin_x = f32::from(chunk_x) * 64.0;
    let origin_z = f32::from(chunk_z) * 64.0;
    let cells = side - 1;
    let step = 64.0 / f32::from(u8::try_from(cells).ok()?);
    let mut vertices = Vec::with_capacity(side * side);
    let mut indices = Vec::with_capacity(cells * cells * 6);

    for z in 0..side {
        for x in 0..side {
            let local_x = -32.0 + f32::from(u8::try_from(x).ok()?) * step;
            let local_z = -32.0 + f32::from(u8::try_from(z).ok()?) * step;
            let sample = world_terrain_sample(origin_x + local_x, origin_z + local_z);
            let world_x = origin_x + local_x;
            let world_z = origin_z + local_z;
            let base = terrain_color_at(sample.surface, world_x, world_z);
            let light = terrain_light_factor_with_center(world_x, world_z, sample.height);
            let elevation_tint = sample.height.max(0.0) * 0.012;
            vertices.push(MeshVertex {
                position: [local_x, sample.height, local_z],
                color: [
                    (base[0] * light + elevation_tint).min(1.0),
                    (base[1] * light + elevation_tint).min(1.0),
                    (base[2] * light + elevation_tint).min(1.0),
                ],
            });
        }
    }

    for z in 0..cells {
        for x in 0..cells {
            let top_left = u16::try_from(z * side + x).ok()?;
            let top_right = top_left + 1;
            let bottom_left = top_left + u16::try_from(side).ok()?;
            let bottom_right = bottom_left + 1;
            indices.extend_from_slice(&[
                top_left,
                bottom_left,
                top_right,
                top_right,
                bottom_left,
                bottom_right,
            ]);
        }
    }

    // Adjacent terrain LODs use grids whose intervals differ by exactly two.
    // Collapse odd edge samples onto their shared coarse-edge segments so 5x5,
    // 9x9, and 17x17 chunks meet without T-junction cracks or neighbour rebuilds.
    if side == 9 || side == 33 {
        for index in (1..side - 1).step_by(2) {
            for edge_index in [
                index,
                index * side,
                index * side + side - 1,
                (side - 1) * side + index,
            ] {
                let (before, after) = if edge_index < side || edge_index >= (side - 1) * side {
                    (edge_index - 1, edge_index + 1)
                } else {
                    (edge_index - side, edge_index + side)
                };
                let before_vertex = *vertices.get(before)?;
                let after_vertex = *vertices.get(after)?;
                let midpoint = vertices.get_mut(edge_index)?;
                midpoint.position[1] = (before_vertex.position[1] + after_vertex.position[1]) * 0.5;
                for channel in 0..3 {
                    midpoint.color[channel] =
                        (before_vertex.color[channel] + after_vertex.color[channel]) * 0.5;
                }
            }
        }
    }

    // Add the road ribbon only to chunks that fully contain its corridor.
    // This avoids drawing duplicate, translated copies in every streamed X column.
    let road_is_inside_chunk = (0..side).all(|z| {
        let local_z = -32.0 + f32::from(u8::try_from(z).expect("road row fits u8")) * step;
        let road = world_road_sample(origin_x, origin_z + local_z);
        let left = road.center_x - road.half_width - road.shoulder_width;
        let right = road.center_x + road.half_width + road.shoulder_width;
        left >= origin_x - 32.0 && right <= origin_x + 32.0
    });
    if road_is_inside_chunk {
        let road_start = u16::try_from(vertices.len()).ok()?;
        for z in 0..side {
            let local_z = -32.0 + f32::from(u8::try_from(z).ok()?) * step;
            let world_z = origin_z + local_z;
            let road = world_road_sample(origin_x, world_z);
            let edge_offsets = [
                -road.half_width - road.shoulder_width,
                -road.half_width,
                road.half_width,
                road.half_width + road.shoulder_width,
            ];
            for (edge_index, offset) in edge_offsets.into_iter().enumerate() {
                let world_x = road.center_x + offset;
                let local_x = world_x - origin_x;
                let sample = world_terrain_sample(world_x, world_z);
                let color = if edge_index == 0 || edge_index == 3 {
                    terrain_surface_color(VehicleSurface::Gravel)
                } else {
                    [0.12, 0.14, 0.17]
                };
                vertices.push(MeshVertex {
                    position: [local_x, sample.height + 0.2, local_z],
                    color,
                });
            }
        }
        for z in 0..cells {
            for band in 0..3 {
                let top_left =
                    road_start + u16::try_from(z * 4 + band).expect("road vertex index fits u16");
                let top_right = top_left + 1;
                let bottom_left = top_left + 4;
                let bottom_right = bottom_left + 1;
                indices.extend_from_slice(&[
                    top_left,
                    bottom_left,
                    top_right,
                    top_right,
                    bottom_left,
                    bottom_right,
                ]);
            }
        }

        // Dash spacing is fixed in world units, not tied to terrain LOD, so
        // markings line up when adjacent chunks use different mesh densities.
        const DASH_COUNT: usize = 8;
        const DASH_LENGTH: f32 = 4.0;
        const DASH_STEP: f32 = 8.0;
        const LINE_HALF_WIDTH: f32 = 0.12;
        for dash in 0..DASH_COUNT {
            let start_z = -32.0 + f32::from(u8::try_from(dash).ok()?) * DASH_STEP;
            let end_z = start_z + DASH_LENGTH;
            let start_world_z = origin_z + start_z;
            let end_world_z = origin_z + end_z;
            let start_road = world_road_sample(origin_x, start_world_z);
            let end_road = world_road_sample(origin_x, end_world_z);
            let start_height =
                world_terrain_sample(start_road.center_x, start_world_z).height + 0.24;
            let end_height = world_terrain_sample(end_road.center_x, end_world_z).height + 0.24;
            let line_start = u16::try_from(vertices.len()).ok()?;
            let line_color = [0.95, 0.78, 0.28];
            vertices.extend_from_slice(&[
                MeshVertex {
                    position: [
                        start_road.center_x - LINE_HALF_WIDTH - origin_x,
                        start_height,
                        start_z,
                    ],
                    color: line_color,
                },
                MeshVertex {
                    position: [
                        start_road.center_x + LINE_HALF_WIDTH - origin_x,
                        start_height,
                        start_z,
                    ],
                    color: line_color,
                },
                MeshVertex {
                    position: [
                        end_road.center_x - LINE_HALF_WIDTH - origin_x,
                        end_height,
                        end_z,
                    ],
                    color: line_color,
                },
                MeshVertex {
                    position: [
                        end_road.center_x + LINE_HALF_WIDTH - origin_x,
                        end_height,
                        end_z,
                    ],
                    color: line_color,
                },
            ]);
            indices.extend_from_slice(&[
                line_start,
                line_start + 2,
                line_start + 1,
                line_start + 1,
                line_start + 2,
                line_start + 3,
            ]);
        }
    }

    // The eastbound spur spans three streamed chunks. Generate only the
    // stations owned by this chunk; shared boundary stations keep edges aligned.
    if chunk_z == 0 {
        let chunk_min_x = origin_x - 32.0;
        let chunk_max_x = origin_x + 32.0;
        let spur_min_x = chunk_min_x.max(0.0);
        let spur_max_x = chunk_max_x.min(160.0);
        if spur_min_x <= spur_max_x {
            let mut stations = Vec::with_capacity(10);
            stations.push(spur_min_x);
            for station in 1..20 {
                let world_x = f32::from(u8::try_from(station).ok()?) * 8.0;
                if world_x > spur_min_x && world_x < spur_max_x {
                    stations.push(world_x);
                }
            }
            if spur_max_x > spur_min_x {
                stations.push(spur_max_x);
            }
            let spur_start = u16::try_from(vertices.len()).ok()?;
            for world_x in &stations {
                for (band, offset) in [-8.0_f32, -5.5, 5.5, 8.0].into_iter().enumerate() {
                    let world_z = offset;
                    let sample = world_terrain_sample(*world_x, world_z);
                    let color = if band == 0 || band == 3 {
                        terrain_surface_color(VehicleSurface::Gravel)
                    } else {
                        [0.12, 0.14, 0.17]
                    };
                    vertices.push(MeshVertex {
                        position: [
                            *world_x - origin_x,
                            sample.height + 0.23,
                            world_z - origin_z,
                        ],
                        color,
                    });
                }
            }
            for station in 0..stations.len().saturating_sub(1) {
                for band in 0..3 {
                    let top_left = spur_start
                        + u16::try_from(station * 4 + band).expect("spur vertex index fits u16");
                    let top_right = top_left + 1;
                    let bottom_left = top_left + 4;
                    let bottom_right = bottom_left + 1;
                    indices.extend_from_slice(&[
                        top_left,
                        top_right,
                        bottom_left,
                        top_right,
                        bottom_right,
                        bottom_left,
                    ]);
                }
            }

            // Keep the spur's centre dashes aligned in absolute world space.
            // Each chunk emits only the complete dash segments it owns.
            const SPUR_DASH_LENGTH: f32 = 4.0;
            const SPUR_DASH_STEP: f32 = 8.0;
            const SPUR_LINE_HALF_WIDTH: f32 = 0.12;
            for dash in 0..20 {
                let start_x = f32::from(u8::try_from(dash).ok()?) * SPUR_DASH_STEP;
                let end_x = start_x + SPUR_DASH_LENGTH;
                if start_x < spur_min_x || end_x > spur_max_x {
                    continue;
                }
                let start_height = world_terrain_sample(start_x, 0.0).height + 0.27;
                let end_height = world_terrain_sample(end_x, 0.0).height + 0.27;
                let line_start = u16::try_from(vertices.len()).ok()?;
                let line_color = [0.95, 0.78, 0.28];
                vertices.extend_from_slice(&[
                    MeshVertex {
                        position: [start_x - origin_x, start_height, -SPUR_LINE_HALF_WIDTH],
                        color: line_color,
                    },
                    MeshVertex {
                        position: [start_x - origin_x, start_height, SPUR_LINE_HALF_WIDTH],
                        color: line_color,
                    },
                    MeshVertex {
                        position: [end_x - origin_x, end_height, -SPUR_LINE_HALF_WIDTH],
                        color: line_color,
                    },
                    MeshVertex {
                        position: [end_x - origin_x, end_height, SPUR_LINE_HALF_WIDTH],
                        color: line_color,
                    },
                ]);
                indices.extend_from_slice(&[
                    line_start,
                    line_start + 1,
                    line_start + 2,
                    line_start + 1,
                    line_start + 3,
                    line_start + 2,
                ]);
            }
        }
    }

    // The northbound branch occupies the X=1 column and descends from
    // the eastbound spur through two streamed Z chunks.
    if chunk_x == 1 {
        let chunk_min_z = origin_z - 32.0;
        let chunk_max_z = origin_z + 32.0;
        let branch_max_z = chunk_max_z.min(0.0);
        let branch_min_z = chunk_min_z.max(-128.0);
        if branch_min_z <= branch_max_z {
            let mut stations = Vec::with_capacity(10);
            stations.push(branch_max_z);
            for station in 1..20 {
                let world_z = -f32::from(u8::try_from(station).ok()?) * 8.0;
                if world_z < branch_max_z && world_z > branch_min_z {
                    stations.push(world_z);
                }
            }
            if branch_min_z < branch_max_z {
                stations.push(branch_min_z);
            }
            let branch_start = u16::try_from(vertices.len()).ok()?;
            for world_z in &stations {
                for (band, offset) in [-8.0_f32, -5.5, 5.5, 8.0].into_iter().enumerate() {
                    let world_x = 80.0 + offset;
                    let sample = world_terrain_sample(world_x, *world_z);
                    let color = if band == 0 || band == 3 {
                        terrain_surface_color(VehicleSurface::Gravel)
                    } else {
                        [0.12, 0.14, 0.17]
                    };
                    vertices.push(MeshVertex {
                        position: [
                            world_x - origin_x,
                            sample.height + 0.23,
                            *world_z - origin_z,
                        ],
                        color,
                    });
                }
            }
            for station in 0..stations.len().saturating_sub(1) {
                for band in 0..3 {
                    let top_left = branch_start
                        + u16::try_from(station * 4 + band).expect("branch vertex index fits u16");
                    let top_right = top_left + 1;
                    let bottom_left = top_left + 4;
                    let bottom_right = bottom_left + 1;
                    indices.extend_from_slice(&[
                        top_left,
                        top_right,
                        bottom_left,
                        top_right,
                        bottom_right,
                        bottom_left,
                    ]);
                }
            }

            // Yellow centre dashes are clipped by ownership, not duplicated
            // at chunk borders, and retain their spacing at both terrain LODs.
            const BRANCH_DASH_LENGTH: f32 = 4.0;
            const BRANCH_DASH_STEP: f32 = 8.0;
            const BRANCH_LINE_HALF_WIDTH: f32 = 0.12;
            for dash in 0..16 {
                let start_z = -f32::from(u8::try_from(dash).ok()?) * BRANCH_DASH_STEP;
                let end_z = start_z - BRANCH_DASH_LENGTH;
                if start_z > branch_max_z || end_z < branch_min_z {
                    continue;
                }
                let start_height = world_terrain_sample(80.0, start_z).height + 0.27;
                let end_height = world_terrain_sample(80.0, end_z).height + 0.27;
                let line_start = u16::try_from(vertices.len()).ok()?;
                let line_color = [0.95, 0.78, 0.28];
                vertices.extend_from_slice(&[
                    MeshVertex {
                        position: [
                            80.0 - BRANCH_LINE_HALF_WIDTH - origin_x,
                            start_height,
                            start_z - origin_z,
                        ],
                        color: line_color,
                    },
                    MeshVertex {
                        position: [
                            80.0 + BRANCH_LINE_HALF_WIDTH - origin_x,
                            start_height,
                            start_z - origin_z,
                        ],
                        color: line_color,
                    },
                    MeshVertex {
                        position: [
                            80.0 - BRANCH_LINE_HALF_WIDTH - origin_x,
                            end_height,
                            end_z - origin_z,
                        ],
                        color: line_color,
                    },
                    MeshVertex {
                        position: [
                            80.0 + BRANCH_LINE_HALF_WIDTH - origin_x,
                            end_height,
                            end_z - origin_z,
                        ],
                        color: line_color,
                    },
                ]);
                indices.extend_from_slice(&[
                    line_start,
                    line_start + 2,
                    line_start + 1,
                    line_start + 1,
                    line_start + 2,
                    line_start + 3,
                ]);
            }

            // Concrete guardrails follow the bridge approach and deck.
            // Their vertices use the same raised terrain samples as the road.
            if chunk_z == -1 {
                let bridge_stations = [-56.0_f32, -64.0, -72.0, -80.0, -88.0];
                for rail_x in [72.0_f32, 88.0] {
                    let rail_start = u16::try_from(vertices.len()).ok()?;
                    for world_z in bridge_stations {
                        let deck_height = world_terrain_sample(rail_x, world_z).height;
                        vertices.extend_from_slice(&[
                            MeshVertex {
                                position: [
                                    rail_x - 0.16 - origin_x,
                                    deck_height + 0.25,
                                    world_z - origin_z,
                                ],
                                color: [0.42, 0.45, 0.48],
                            },
                            MeshVertex {
                                position: [
                                    rail_x + 0.16 - origin_x,
                                    deck_height + 0.25,
                                    world_z - origin_z,
                                ],
                                color: [0.42, 0.45, 0.48],
                            },
                            MeshVertex {
                                position: [
                                    rail_x - 0.16 - origin_x,
                                    deck_height + 1.1,
                                    world_z - origin_z,
                                ],
                                color: [0.58, 0.61, 0.64],
                            },
                            MeshVertex {
                                position: [
                                    rail_x + 0.16 - origin_x,
                                    deck_height + 1.1,
                                    world_z - origin_z,
                                ],
                                color: [0.58, 0.61, 0.64],
                            },
                        ]);
                    }
                    for station in 0..bridge_stations.len() - 1 {
                        let base = rail_start
                            + u16::try_from(station * 4).expect("rail vertex offset fits u16");
                        indices.extend_from_slice(&[
                            base,
                            base + 4,
                            base + 2,
                            base + 2,
                            base + 4,
                            base + 6,
                            base + 1,
                            base + 3,
                            base + 5,
                            base + 3,
                            base + 7,
                            base + 5,
                        ]);
                    }
                }

                // Two square piers support the centre of the bridge span.
                for pier_x in [76.0_f32, 84.0] {
                    let deck_height = world_terrain_sample(pier_x, -72.0).height;
                    let base_height = deck_height - 4.0;
                    let half_width = 0.42;
                    let half_depth = 0.42;
                    let pier_start = u16::try_from(vertices.len()).ok()?;
                    for (y, x_offset, z_offset) in [
                        (base_height, -half_width, -half_depth),
                        (base_height, half_width, -half_depth),
                        (base_height, half_width, half_depth),
                        (base_height, -half_width, half_depth),
                        (deck_height - 0.2, -half_width, -half_depth),
                        (deck_height - 0.2, half_width, -half_depth),
                        (deck_height - 0.2, half_width, half_depth),
                        (deck_height - 0.2, -half_width, half_depth),
                    ] {
                        vertices.push(MeshVertex {
                            position: [
                                pier_x + x_offset - origin_x,
                                y,
                                -72.0 + z_offset - origin_z,
                            ],
                            color: [0.38, 0.4, 0.43],
                        });
                    }
                    for face in [
                        [0_u16, 1, 5, 4],
                        [1, 2, 6, 5],
                        [2, 3, 7, 6],
                        [3, 0, 4, 7],
                        [4, 5, 6, 7],
                    ] {
                        indices.extend_from_slice(&[
                            pier_start + face[0],
                            pier_start + face[1],
                            pier_start + face[2],
                            pier_start + face[0],
                            pier_start + face[2],
                            pier_start + face[3],
                        ]);
                    }
                }
            }
        }
    }

    // A short vertical skirt hides cracks where a 9x9 chunk meets a 5x5 LOD
    // chunk. Each edge is generated from that chunk's own border samples, so
    // the overlap remains valid even when the two edge profiles differ.
    let mut append_skirt = |edge: Vec<usize>| -> Option<()> {
        let mut minimum_height = f32::INFINITY;
        let mut maximum_height = f32::NEG_INFINITY;
        for index in &edge {
            let height = vertices.get(*index)?.position[1];
            if !height.is_finite() {
                return None;
            }
            minimum_height = minimum_height.min(height);
            maximum_height = maximum_height.max(height);
        }
        // Scale the skirt to the edge's relief so steep biome transitions and
        // high ridges remain covered without making every chunk excessively deep.
        let skirt_depth = WORLD_TERRAIN_SKIRT_DEPTH.max(maximum_height - minimum_height + 4.0);
        if !skirt_depth.is_finite() {
            return None;
        }
        for pair in edge.windows(2) {
            let top_a = *vertices.get(pair[0])?;
            let top_b = *vertices.get(pair[1])?;
            let base = u16::try_from(vertices.len()).ok()?;
            let mut bottom_a = top_a;
            bottom_a.position[1] -= skirt_depth;
            let mut bottom_b = top_b;
            bottom_b.position[1] -= skirt_depth;
            vertices.extend_from_slice(&[top_a, bottom_a, top_b, bottom_b]);
            indices.extend_from_slice(&[base, base + 1, base + 2, base + 2, base + 1, base + 3]);
        }
        Some(())
    };
    append_skirt((0..side).collect())?;
    append_skirt((0..side).map(|z| z * side + side - 1).collect())?;
    append_skirt(((side - 1) * side..side * side).collect())?;
    append_skirt((0..side).rev().map(|z| z * side).collect())?;
    Some((vertices, indices))
}

fn cube_data() -> (Vec<MeshVertex>, Vec<u16>) {
    let faces = [
        (
            [
                [-1.0, -1.0, 1.0],
                [1.0, -1.0, 1.0],
                [1.0, 1.0, 1.0],
                [-1.0, 1.0, 1.0],
            ],
            [0.08, 0.78, 1.0],
        ),
        (
            [
                [1.0, -1.0, -1.0],
                [-1.0, -1.0, -1.0],
                [-1.0, 1.0, -1.0],
                [1.0, 1.0, -1.0],
            ],
            [0.12, 0.30, 0.82],
        ),
        (
            [
                [1.0, -1.0, 1.0],
                [1.0, -1.0, -1.0],
                [1.0, 1.0, -1.0],
                [1.0, 1.0, 1.0],
            ],
            [0.55, 0.20, 0.95],
        ),
        (
            [
                [-1.0, -1.0, -1.0],
                [-1.0, -1.0, 1.0],
                [-1.0, 1.0, 1.0],
                [-1.0, 1.0, -1.0],
            ],
            [0.12, 0.88, 0.72],
        ),
        (
            [
                [-1.0, 1.0, 1.0],
                [1.0, 1.0, 1.0],
                [1.0, 1.0, -1.0],
                [-1.0, 1.0, -1.0],
            ],
            [0.16, 0.48, 0.92],
        ),
        (
            [
                [-1.0, -1.0, -1.0],
                [1.0, -1.0, -1.0],
                [1.0, -1.0, 1.0],
                [-1.0, -1.0, 1.0],
            ],
            [0.06, 0.20, 0.52],
        ),
    ];

    let mut vertices = Vec::with_capacity(24);
    let mut indices = Vec::with_capacity(36);
    for (face_index, (corners, color)) in faces.into_iter().enumerate() {
        for position in corners {
            vertices.push(MeshVertex { position, color });
        }
        let base = u16::try_from(face_index * 4).expect("cube vertex offset fits u16");
        indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }
    (vertices, indices)
}

#[cfg(test)]
mod tests {
    #[test]
    fn character_mesh_has_finite_ellipsoid_geometry() {
        let (vertices, indices) = super::character_data();
        assert_eq!(vertices.len(), 221);
        assert_eq!(indices.len(), 1_152);
        assert!(super::valid_index_data(vertices.len(), &indices));
        for triangle in indices.chunks_exact(3) {
            let a = vertices[usize::from(triangle[0])].position;
            let b = vertices[usize::from(triangle[1])].position;
            let c = vertices[usize::from(triangle[2])].position;
            let ab = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
            let ac = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
            let normal = [
                ab[1] * ac[2] - ab[2] * ac[1],
                ab[2] * ac[0] - ab[0] * ac[2],
                ab[0] * ac[1] - ab[1] * ac[0],
            ];
            let center = [a[0] + b[0] + c[0], a[1] + b[1] + c[1], a[2] + b[2] + c[2]];
            let facing = normal[0] * center[0] + normal[1] * center[1] + normal[2] * center[2];
            if facing.abs() > 1.0e-6 {
                assert!(facing > 0.0);
            }
        }
        assert!(vertices.iter().all(|vertex| {
            vertex.position.iter().all(|value| value.is_finite())
                && vertex.color.iter().all(|value| value.is_finite())
        }));
    }

    use super::*;

    #[test]
    fn cube_lod_preserves_cube_topology_with_fewer_vertices() {
        let (vertices, indices) = cube_lod_data();
        assert_eq!(vertices.len(), 8);
        assert_eq!(indices.len(), 36);
        assert!(valid_index_data(vertices.len(), &indices));
        assert!(vertices.iter().all(|vertex| {
            vertex
                .position
                .iter()
                .chain(vertex.color.iter())
                .all(|value| value.is_finite())
        }));
    }

    #[test]
    fn pyramid_has_valid_indexed_triangles() {
        let (vertices, indices) = pyramid_data();
        assert_eq!(vertices.len(), 5);
        assert_eq!(indices.len(), 18);
        assert!(valid_index_data(vertices.len(), &indices));
    }

    #[test]
    fn crystal_has_eight_valid_facets() {
        let (vertices, indices) = crystal_data();
        assert_eq!(vertices.len(), 6);
        assert_eq!(indices.len(), 24);
        assert!(valid_index_data(vertices.len(), &indices));
        assert!(
            vertices
                .iter()
                .all(|vertex| vertex.position.iter().all(|v| v.is_finite()))
        );
    }

    #[test]
    fn world_chunks_share_edges_across_positive_and_negative_coordinates() {
        let northwest = world_terrain_chunk_data(-3, 2, 9).expect("northwest world chunk");
        let northeast = world_terrain_chunk_data(-2, 2, 9).expect("northeast world chunk");
        let southwest = world_terrain_chunk_data(-3, 3, 9).expect("southwest world chunk");
        let southeast = world_terrain_chunk_data(-2, 3, 9).expect("southeast world chunk");

        let world_vertex = |vertex: MeshVertex, center_x: f32, center_z: f32| {
            (
                [
                    vertex.position[0] + center_x,
                    vertex.position[1],
                    vertex.position[2] + center_z,
                ],
                vertex.color,
            )
        };
        let east_edge = |vertices: &[MeshVertex], center_x: f32, center_z: f32| {
            (0..9)
                .map(|row| world_vertex(vertices[row * 9 + 8], center_x, center_z))
                .collect::<Vec<_>>()
        };
        let west_edge = |vertices: &[MeshVertex], center_x: f32, center_z: f32| {
            (0..9)
                .map(|row| world_vertex(vertices[row * 9], center_x, center_z))
                .collect::<Vec<_>>()
        };
        let south_edge = |vertices: &[MeshVertex], center_x: f32, center_z: f32| {
            vertices[72..81]
                .iter()
                .copied()
                .map(|vertex| world_vertex(vertex, center_x, center_z))
                .collect::<Vec<_>>()
        };
        let north_edge = |vertices: &[MeshVertex], center_x: f32, center_z: f32| {
            vertices[0..9]
                .iter()
                .copied()
                .map(|vertex| world_vertex(vertex, center_x, center_z))
                .collect::<Vec<_>>()
        };

        assert_eq!(
            east_edge(&northwest.0, -192.0, 128.0),
            west_edge(&northeast.0, -128.0, 128.0)
        );
        assert_eq!(
            east_edge(&southwest.0, -192.0, 192.0),
            west_edge(&southeast.0, -128.0, 192.0)
        );
        assert_eq!(
            south_edge(&northwest.0, -192.0, 128.0),
            north_edge(&southwest.0, -192.0, 192.0)
        );
        assert_eq!(
            south_edge(&northeast.0, -128.0, 128.0),
            north_edge(&southeast.0, -128.0, 192.0)
        );
    }

    #[test]
    fn world_chunk_lod_uses_expected_grid_and_rejects_invalid_inputs() {
        let detailed = world_terrain_chunk_data(0, 0, 33).expect("detailed chunk");
        let distant = world_terrain_chunk_data(0, 0, 5).expect("distant chunk");
        assert_eq!(detailed.0.len(), 1801);
        assert_eq!(
            distant.0.len(),
            25 + 4 * 4 * 4 + 5 * 4 + 8 * 4 + 5 * 4 + 4 * 4
        );
        assert_eq!(detailed.1.len(), 7632);
        assert_eq!(
            distant.1.len(),
            96 + 4 * 4 * 6 + 4 * 3 * 6 + 8 * 6 + 4 * 3 * 6 + 4 * 6
        );
        assert!(valid_index_data(detailed.0.len(), &detailed.1));
        assert!(valid_index_data(distant.0.len(), &distant.1));
        for (vertices, _) in [&detailed, &distant] {
            assert!(vertices.iter().all(|vertex| {
                vertex
                    .position
                    .iter()
                    .chain(vertex.color.iter())
                    .all(|value| value.is_finite())
            }));
        }
        let skirt_vertex_count = 4 * (5 - 1) * 4;
        let skirt_start = distant.0.len() - skirt_vertex_count;
        for (skirt_index, skirt) in distant.0[skirt_start..].chunks_exact(4).enumerate() {
            let first_depth = skirt[0].position[1] - skirt[1].position[1];
            let second_depth = skirt[2].position[1] - skirt[3].position[1];
            assert!(
                first_depth.is_finite()
                    && second_depth.is_finite()
                    && (first_depth - second_depth).abs() < 1.0e-4
                    && first_depth + 1.0e-4 >= WORLD_TERRAIN_SKIRT_DEPTH,
                "skirt {skirt_index} has depths {first_depth} and {second_depth}"
            );
        }
        assert!(world_terrain_chunk_data(i32::MAX, 0, 9).is_none());
        assert!(world_terrain_chunk_data(0, 0, 7).is_none());
    }

    #[test]
    fn terrain_detail_noise_is_continuous_across_chunk_boundaries() {
        for boundary in [-768.0_f32, -64.0, 0.0, 64.0, 768.0] {
            for offset in [-18.0_f32, -4.5, 0.0, 4.5, 18.0] {
                let z = boundary + offset;
                let left = terrain_detail_noise(boundary - 0.001, z, 18.0);
                let right = terrain_detail_noise(boundary + 0.001, z, 18.0);
                assert!(
                    (left - right).abs() < 0.001,
                    "noise discontinuity at x={boundary}, z={z}: {left} vs {right}"
                );
            }
        }
        for boundary in [-768.0_f32, -64.0, 0.0, 64.0, 768.0] {
            for offset in [-18.0_f32, -4.5, 0.0, 4.5, 18.0] {
                let x = boundary + offset;
                let north = terrain_detail_noise(x, boundary - 0.001, 4.5);
                let south = terrain_detail_noise(x, boundary + 0.001, 4.5);
                assert!(
                    (north - south).abs() < 0.001,
                    "noise discontinuity at x={x}, z={boundary}: {north} vs {south}"
                );
            }
        }
    }

    #[test]
    fn terrain_detail_noise_is_smooth_deterministic_and_bounded() {
        for (x, z) in [(0.0, 0.0), (-700.0, 120.0), (700.0, -650.0)] {
            let first = terrain_detail_noise(x, z, 18.0);
            assert_eq!(first, terrain_detail_noise(x, z, 18.0));
            assert!((0.0..=1.0).contains(&first));
            let nearby = terrain_detail_noise(x + 0.01, z + 0.01, 18.0);
            assert!((first - nearby).abs() < 0.01);
        }
        assert_eq!(terrain_detail_noise(f32::NAN, 0.0, 18.0), 0.5);
    }

    #[test]
    fn terrain_directional_lighting_is_deterministic_and_bounded() {
        for (x, z) in [(0.0, 0.0), (700.0, 120.0), (-700.0, 120.0), (120.0, -700.0)] {
            let first = terrain_light_factor(x, z);
            let second = terrain_light_factor(x, z);
            assert!(first.is_finite());
            assert!((0.72..=1.0).contains(&first));
            assert_eq!(first, second);
        }
    }

    #[test]
    fn world_chunk_vertex_colors_include_slope_lighting() {
        for side in [5, 9, 17, 33] {
            let (vertices, _) = world_terrain_chunk_data(11, 0, side).expect("sand-region chunk");
            let middle = side / 2;
            let vertex = vertices[middle * side + middle];
            let world_x = 11.0 * 64.0;
            let world_z = 0.0;
            let sample = world_terrain_sample(world_x, world_z);
            let base = terrain_color_at(sample.surface, world_x, world_z);
            let light = terrain_light_factor(world_x, world_z);
            let elevation_tint = sample.height.max(0.0) * 0.012;
            for channel in 0..3 {
                let expected = (base[channel] * light + elevation_tint).min(1.0);
                assert!(
                    (vertex.color[channel] - expected).abs() < 1.0e-5,
                    "side {side} channel {channel} did not include terrain lighting"
                );
            }
        }
    }

    #[test]
    fn detailed_chunk_edges_collapse_midpoints_for_distant_lod_seams() {
        let (vertices, _) = world_terrain_chunk_data(3, -4, 9).expect("detailed chunk");
        let side = 9;
        for index in (1..side - 1).step_by(2) {
            let edge_indices = [
                index,
                index * side,
                index * side + side - 1,
                (side - 1) * side + index,
            ];
            for edge_index in edge_indices {
                let (before, after) = if edge_index < side || edge_index >= (side - 1) * side {
                    (edge_index - 1, edge_index + 1)
                } else {
                    (edge_index - side, edge_index + side)
                };
                let expected_height =
                    (vertices[before].position[1] + vertices[after].position[1]) * 0.5;
                assert!(
                    (vertices[edge_index].position[1] - expected_height).abs() < 1.0e-5,
                    "edge midpoint {edge_index} does not lie on the coarse edge"
                );
                for channel in 0..3 {
                    let expected_color =
                        (vertices[before].color[channel] + vertices[after].color[channel]) * 0.5;
                    assert!(
                        (vertices[edge_index].color[channel] - expected_color).abs() < 1.0e-5,
                        "edge midpoint {edge_index} has discontinuous color channel {channel}"
                    );
                }
            }
        }
    }

    #[test]
    fn terrain_skirts_extend_below_high_relief_edges_in_every_biome() {
        for (chunk_x, chunk_z) in [(11, 0), (-11, 0), (0, -11), (0, 11)] {
            for side in [5, 9, 17, 33] {
                let (vertices, _) =
                    world_terrain_chunk_data(chunk_x, chunk_z, side).expect("biome chunk");
                let skirt_vertices_per_edge = (side - 1) * 4;
                let skirt_vertex_count = 4 * skirt_vertices_per_edge;
                let mut skirt_offset = vertices.len() - skirt_vertex_count;

                let edges = [
                    (0..side).collect::<Vec<_>>(),
                    (0..side).map(|z| z * side + side - 1).collect(),
                    ((side - 1) * side..side * side).collect(),
                    (0..side).rev().map(|z| z * side).collect(),
                ];
                for edge in edges {
                    let edge_min = edge
                        .iter()
                        .map(|index| vertices[*index].position[1])
                        .fold(f32::INFINITY, f32::min);
                    let edge_skirts =
                        &vertices[skirt_offset..skirt_offset + skirt_vertices_per_edge];
                    for quad in edge_skirts.chunks_exact(4) {
                        assert!(quad[1].position[1] <= edge_min - 4.0);
                        assert!(quad[3].position[1] <= edge_min - 4.0);
                    }
                    skirt_offset += skirt_vertices_per_edge;
                }
            }
        }
    }

    #[test]
    fn world_chunk_road_ribbon_is_raised_continuous_and_inside_chunk_edges() {
        for side in [5, 9, 17, 33] {
            let (vertices, indices) = world_terrain_chunk_data(0, 0, side).expect("world chunk");
            let road_start = side * side;
            let road_vertices = &vertices[road_start..road_start + side * 4];
            assert_eq!(road_vertices.len(), side * 4);
            assert!(road_vertices.iter().all(|vertex| {
                vertex
                    .position
                    .iter()
                    .chain(vertex.color.iter())
                    .all(|value| value.is_finite())
            }));
            for row in 0..side {
                let world_z = -32.0
                    + f32::from(u8::try_from(row).expect("road row fits u8"))
                        * (64.0 / f32::from(u8::try_from(side - 1).expect("road side fits u8")));
                let center = world_road_sample(0.0, world_z).center_x;
                let left = road_vertices[row * 4 + 1];
                let right = road_vertices[row * 4 + 2];
                assert!((left.position[0] - (center - 5.5)).abs() < 1.0e-4);
                assert!((right.position[0] - (center + 5.5)).abs() < 1.0e-4);
                assert!(left.position[1] > world_terrain_sample(center - 5.5, world_z).height);
                assert!(right.position[1] > world_terrain_sample(center + 5.5, world_z).height);
            }
            assert!(valid_index_data(vertices.len(), &indices));
        }
    }

    #[test]
    fn road_centre_markings_have_lod_independent_world_spacing() {
        for side in [5, 9, 17, 33] {
            let (vertices, indices) = world_terrain_chunk_data(0, 0, side).expect("road chunk");
            let base_vertices = side * side;
            let ribbon_vertices = side * 4;
            let marking_start = base_vertices + ribbon_vertices;
            let markings = &vertices[marking_start..marking_start + 8 * 4];
            assert_eq!(markings.len(), 32);
            for dash in 0..8 {
                let segment = &markings[dash * 4..dash * 4 + 4];
                assert!((segment[1].position[0] - segment[0].position[0] - 0.24).abs() < 1.0e-4);
                assert!((segment[3].position[0] - segment[2].position[0] - 0.24).abs() < 1.0e-4);
                assert!((segment[2].position[2] - segment[0].position[2] - 4.0).abs() < 1.0e-4);
                assert!(
                    segment
                        .iter()
                        .all(|vertex| vertex.color == [0.95, 0.78, 0.28])
                );
            }
            assert!(valid_index_data(vertices.len(), &indices));
        }
    }

    #[test]
    fn eastbound_spur_mesh_continues_across_streamed_chunks() {
        for side in [5, 9, 17, 33] {
            for (chunk_x, first_x, station_count) in [(0, 0.0, 5), (1, 32.0, 9), (2, 96.0, 9)] {
                let (vertices, indices) =
                    world_terrain_chunk_data(chunk_x, 0, side).expect("spur chunk");
                let road_vertices = if chunk_x == 0 { side * 4 + 8 * 4 } else { 0 };
                let spur_start = side * side + road_vertices;
                let spur = &vertices[spur_start..spur_start + station_count * 4];
                assert_eq!(spur.len(), station_count * 4);
                for station in 0..station_count {
                    let row = &spur[station * 4..station * 4 + 4];
                    let world_x =
                        first_x + f32::from(u8::try_from(station).expect("station fits u8")) * 8.0;
                    let origin_x =
                        f32::from(i16::try_from(chunk_x).expect("chunk x fits i16")) * 64.0;
                    assert!(row.iter().all(|vertex| {
                        (vertex.position[0] + origin_x - world_x).abs() < 1.0e-4
                    }));
                    assert!(row.iter().all(|vertex| vertex.position[1] > -30.0));
                    assert!((row[1].position[2] - row[0].position[2] - 2.5).abs() < 1.0e-4);
                }
                assert!(valid_index_data(vertices.len(), &indices));
            }
        }
        let unrelated = world_terrain_chunk_data(0, 1, 9).expect("adjacent chunk");
        assert_eq!(unrelated.0.len(), 81 + 4 * 8 * 4 + 9 * 4 + 8 * 4);
    }

    #[test]
    fn eastbound_spur_markings_keep_world_spacing_across_chunks_and_lods() {
        for side in [5, 9, 17, 33] {
            for (chunk_x, first_dash, dash_count, station_count) in
                [(0, 0.0, 4, 5), (1, 32.0, 8, 9), (2, 96.0, 8, 9)]
            {
                let (vertices, indices) =
                    world_terrain_chunk_data(chunk_x, 0, side).expect("spur marking chunk");
                let primary_road_vertices = if chunk_x == 0 { side * 4 + 8 * 4 } else { 0 };
                let spur_start = side * side + primary_road_vertices;
                let marking_start = spur_start + station_count * 4;
                let markings = &vertices[marking_start..marking_start + dash_count * 4];
                assert_eq!(markings.len(), dash_count * 4);

                for dash in 0..dash_count {
                    let segment = &markings[dash * 4..dash * 4 + 4];
                    let world_start =
                        first_dash + f32::from(u8::try_from(dash).expect("dash fits u8")) * 8.0;
                    let origin_x =
                        f32::from(i16::try_from(chunk_x).expect("chunk fits i16")) * 64.0;
                    assert!((segment[0].position[0] + origin_x - world_start).abs() < 1.0e-4);
                    assert!((segment[2].position[0] - segment[0].position[0] - 4.0).abs() < 1.0e-4);
                    assert!(
                        (segment[1].position[2] - segment[0].position[2] - 0.24).abs() < 1.0e-4
                    );
                    assert!(
                        segment
                            .iter()
                            .all(|vertex| vertex.color == [0.95, 0.78, 0.28])
                    );
                }
                assert!(valid_index_data(vertices.len(), &indices));
            }
        }
    }

    #[test]
    fn northbound_branch_mesh_continues_across_streamed_chunks_and_lods() {
        for side in [5, 9, 17, 33] {
            for (chunk_z, first_z, station_count, dash_count) in
                [(0, 0.0, 5, 4), (-1, -32.0, 9, 8), (-2, -96.0, 5, 4)]
            {
                let (vertices, indices) =
                    world_terrain_chunk_data(1, chunk_z, side).expect("northbound branch chunk");
                let spur_vertices = if chunk_z == 0 { 9 * 4 + 8 * 4 } else { 0 };
                let branch_start = side * side + spur_vertices;
                let markings_start = branch_start + station_count * 4;
                let markings = &vertices[markings_start..markings_start + dash_count * 4];
                for dash in 0..dash_count {
                    let segment = &markings[dash * 4..dash * 4 + 4];
                    let chunk_origin_z =
                        f32::from(i16::try_from(chunk_z).expect("chunk fits i16")) * 64.0;
                    let local_start = first_z - chunk_origin_z;
                    let expected_start =
                        local_start - f32::from(u8::try_from(dash).expect("dash fits u8")) * 8.0;
                    assert!((segment[0].position[2] - expected_start).abs() < 1.0e-4);
                    assert!((segment[2].position[2] - segment[0].position[2] + 4.0).abs() < 1.0e-4);
                    assert!(
                        segment
                            .iter()
                            .all(|vertex| vertex.color == [0.95, 0.78, 0.28])
                    );
                }
                assert!(valid_index_data(vertices.len(), &indices));
            }
        }
    }

    #[test]
    fn northbound_bridge_has_guardrails_and_support_piers_at_both_lods() {
        for side in [5, 9, 17, 33] {
            let (vertices, indices) = world_terrain_chunk_data(1, -1, side).expect("bridge chunk");
            let lower_rail_count = vertices
                .iter()
                .filter(|vertex| vertex.color == [0.42, 0.45, 0.48])
                .count();
            let upper_rail_count = vertices
                .iter()
                .filter(|vertex| vertex.color == [0.58, 0.61, 0.64])
                .count();
            let pier_count = vertices
                .iter()
                .filter(|vertex| vertex.color == [0.38, 0.4, 0.43])
                .count();
            assert_eq!(lower_rail_count, 20);
            assert_eq!(upper_rail_count, 20);
            assert_eq!(pier_count, 16);
            assert!(valid_index_data(vertices.len(), &indices));

            let bridge_rail_height = world_terrain_sample(72.0, -72.0).height + 1.1;
            assert!(vertices.iter().any(|vertex| {
                ((vertex.position[0] - 7.84).abs() < 1.0e-4
                    || (vertex.position[0] - 8.16).abs() < 1.0e-4)
                    && (vertex.position[2] + 8.0).abs() < 1.0e-4
                    && (vertex.position[1] - bridge_rail_height).abs() < 1.0e-4
                    && vertex.color == [0.58, 0.61, 0.64]
            }));
        }
    }

    #[test]
    fn road_ribbon_is_not_duplicated_into_distant_x_chunks() {
        let road_chunk = world_terrain_chunk_data(0, 0, 9).expect("road chunk");
        let distant_chunk = world_terrain_chunk_data(1, 0, 9).expect("distant chunk");
        assert_eq!(
            road_chunk.0.len(),
            81 + 4 * 8 * 4 + 9 * 4 + 8 * 4 + 5 * 4 + 4 * 4
        );
        // The neighbouring chunk owns the eastbound spur and northbound branch,
        // but not the primary winding road ribbon.
        assert_eq!(
            distant_chunk.0.len(),
            81 + 9 * 4 + 8 * 4 + 5 * 4 + 4 * 4 + 4 * 8 * 4
        );
        assert_eq!(
            distant_chunk.1.len(),
            384 + 8 * 3 * 6 + 8 * 6 + 4 * 3 * 6 + 4 * 6 + 4 * 8 * 6
        );
    }

    #[test]
    fn mixed_world_chunk_lods_share_identical_east_west_edge_samples() {
        let detailed = world_terrain_chunk_data(0, 0, 33).expect("detailed chunk");
        let distant = world_terrain_chunk_data(1, 0, 17).expect("distant chunk");
        for (detailed_row, distant_row) in (0..=16).map(|row| (row * 2, row)) {
            let detailed_vertex = detailed.0[detailed_row * 33 + 32];
            let distant_vertex = distant.0[distant_row * 17];
            let detailed_world_x = detailed_vertex.position[0];
            let distant_world_x = distant_vertex.position[0] + 64.0;
            assert!((detailed_world_x - 32.0).abs() < 1.0e-4);
            assert!((distant_world_x - 32.0).abs() < 1.0e-4);
            assert_eq!(detailed_vertex.position[1], distant_vertex.position[1]);
            assert_eq!(detailed_vertex.position[2], distant_vertex.position[2]);
            assert_eq!(detailed_vertex.color, distant_vertex.color);
        }
        assert!(valid_index_data(detailed.0.len(), &detailed.1));
        assert!(valid_index_data(distant.0.len(), &distant.1));
    }

    #[test]
    fn terrain_lighting_is_identical_on_all_adjacent_chunk_edges() {
        for side in [5, 9, 17, 33] {
            for (chunk_x, chunk_z) in [(-12, -12), (-1, -1), (0, 0), (10, 10)] {
                let current = world_terrain_chunk_data(chunk_x, chunk_z, side)
                    .expect("current terrain chunk");
                let east = world_terrain_chunk_data(chunk_x + 1, chunk_z, side)
                    .expect("east terrain chunk");
                let south = world_terrain_chunk_data(chunk_x, chunk_z + 1, side)
                    .expect("south terrain chunk");

                for row in 0..side {
                    let current_east = current.0[row * side + side - 1];
                    let east_west = east.0[row * side];
                    assert_eq!(current_east.position[1], east_west.position[1]);
                    assert_eq!(current_east.color, east_west.color);

                    let current_south = current.0[(side - 1) * side + row];
                    let south_north = south.0[row];
                    assert_eq!(current_south.position[1], south_north.position[1]);
                    assert_eq!(current_south.color, south_north.color);
                }
            }
        }
    }

    #[test]
    fn terrain_surface_palette_distinguishes_all_driving_zones() {
        let colors = [
            terrain_surface_color(VehicleSurface::Asphalt),
            terrain_surface_color(VehicleSurface::Gravel),
            terrain_surface_color(VehicleSurface::Mud),
            terrain_surface_color(VehicleSurface::Sand),
            terrain_surface_color(VehicleSurface::Snow),
            terrain_surface_color(VehicleSurface::Rock),
        ];
        for color in colors {
            assert!(
                color
                    .iter()
                    .all(|component| (0.0..=1.0).contains(component))
            );
        }
        for (index, first) in colors.iter().enumerate() {
            for second in colors.iter().skip(index + 1) {
                assert_ne!(first, second);
            }
        }
    }

    #[test]
    fn terrain_chunks_have_valid_grids_and_matching_shared_edges() {
        let chunks = [
            terrain_chunk_data(0, 0, 9).expect("north-west chunk"),
            terrain_chunk_data(1, 0, 9).expect("north-east chunk"),
            terrain_chunk_data(0, 1, 9).expect("south-west chunk"),
            terrain_chunk_data(1, 1, 9).expect("south-east chunk"),
        ];
        for (vertices, indices) in &chunks {
            assert_eq!(vertices.len(), 9 * 9);
            assert_eq!(indices.len(), 8 * 8 * 6);
            assert!(valid_index_data(vertices.len(), indices));
            assert!(vertices.iter().all(|vertex| {
                vertex
                    .position
                    .iter()
                    .chain(vertex.color.iter())
                    .all(|value| value.is_finite())
            }));
        }
        let edge = |vertices: &[MeshVertex], x: usize| {
            (0..9)
                .map(|z| {
                    let vertex = vertices[z * 9 + x];
                    (vertex.position[1], vertex.color)
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(edge(&chunks[0].0, 8), edge(&chunks[1].0, 0));
        assert_eq!(edge(&chunks[2].0, 8), edge(&chunks[3].0, 0));
        let south_edge = |vertices: &[MeshVertex], z: usize| {
            (0..9)
                .map(|x| {
                    let vertex = vertices[z * 9 + x];
                    (vertex.position[1], vertex.color)
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(south_edge(&chunks[0].0, 8), south_edge(&chunks[2].0, 0));
        assert_eq!(south_edge(&chunks[1].0, 8), south_edge(&chunks[3].0, 0));
        assert!(terrain_chunk_data(2, 0, 9).is_none());
        assert!(terrain_chunk_data(0, 2, 9).is_none());
    }

    #[test]
    fn terrain_lod_uses_quarter_vertex_count_and_keeps_shared_edges() {
        let northwest = terrain_chunk_data(0, 0, 5).expect("north-west LOD chunk");
        let northeast = terrain_chunk_data(1, 0, 5).expect("north-east LOD chunk");
        assert_eq!(northwest.0.len(), 25);
        assert_eq!(northwest.1.len(), 4 * 4 * 6);
        assert!(valid_index_data(northwest.0.len(), &northwest.1));
        let west_edge = (0..5)
            .map(|z| {
                let vertex = northwest.0[z * 5 + 4];
                (vertex.position[1], vertex.color)
            })
            .collect::<Vec<_>>();
        let east_edge = (0..5)
            .map(|z| {
                let vertex = northeast.0[z * 5];
                (vertex.position[1], vertex.color)
            })
            .collect::<Vec<_>>();
        assert_eq!(west_edge, east_edge);
        assert!(terrain_chunk_data(0, 0, 4).is_none());
    }

    #[test]
    fn cube_uses_shared_face_vertices_and_indexed_triangles() {
        let (vertices, indices) = cube_data();
        assert_eq!(vertices.len(), 24);
        assert_eq!(indices.len(), 36);
        assert_eq!(indices.len() % 3, 0);
        assert!(
            indices
                .iter()
                .all(|index| usize::from(*index) < vertices.len())
        );
        assert!(vertices.iter().all(|vertex| {
            vertex
                .position
                .iter()
                .chain(vertex.color.iter())
                .all(|component| component.is_finite())
        }));
    }

    #[test]
    fn cube_faces_have_independent_material_colors() {
        let (vertices, _) = cube_data();
        let distinct_colors: std::collections::HashSet<[u32; 3]> = vertices
            .chunks_exact(4)
            .map(|face| face[0].color.map(f32::to_bits))
            .collect();
        assert_eq!(distinct_colors.len(), 6);
    }

    #[test]
    fn mesh_index_validation_rejects_invalid_triangles_and_references() {
        assert!(valid_index_data(3, &[0, 1, 2]));
        assert!(!valid_index_data(3, &[]));
        assert!(!valid_index_data(3, &[0, 1]));
        assert!(!valid_index_data(3, &[0, 1, 3]));
    }
}

#[cfg(test)]
mod environment_mesh_tests {
    use super::*;

    #[test]
    fn dedicated_environment_meshes_have_valid_indexed_geometry() {
        for (vertices, indices) in [
            environment_tree_data(),
            environment_boulder_data(),
            environment_shrub_data(),
        ] {
            assert!(!vertices.is_empty());
            assert!(valid_index_data(vertices.len(), &indices));
            assert!(vertices.iter().all(|vertex| {
                vertex
                    .position
                    .iter()
                    .chain(vertex.color.iter())
                    .all(|value| value.is_finite())
            }));
        }
    }

    #[test]
    fn environment_meshes_have_distinct_geometry_budgets() {
        let tree = environment_tree_data();
        let boulder = environment_boulder_data();
        let shrub = environment_shrub_data();
        assert_ne!(tree.0.len(), boulder.0.len());
        assert_ne!(boulder.0.len(), shrub.0.len());
    }
}

#[cfg(test)]
mod vehicle_mesh_tests {
    use super::*;

    #[test]
    fn terrain_color_variation_is_stable_and_bounded() {
        let first = terrain_color_at(VehicleSurface::Sand, 700.0, 120.0);
        let repeated = terrain_color_at(VehicleSurface::Sand, 700.0, 120.0);
        let nearby = terrain_color_at(VehicleSurface::Sand, 701.0, 120.0);
        assert_eq!(first, repeated);
        assert_ne!(first, nearby);
        assert!(first.iter().all(|channel| (0.0..=1.0).contains(channel)));
    }

    #[test]
    fn biome_colour_blends_are_smooth_and_reach_their_target_palette() {
        for (surface, boundary_x, boundary_z, direction) in [
            (VehicleSurface::Sand, 650.0, 120.0, 0.0),
            (VehicleSurface::Mud, -650.0, 120.0, 1.0),
            (VehicleSurface::Snow, 120.0, -650.0, 2.0),
        ] {
            let near = if direction == 0.0 {
                terrain_color_at(surface, boundary_x + 1.0, boundary_z)
            } else if direction == 1.0 {
                terrain_color_at(surface, boundary_x - 1.0, boundary_z)
            } else {
                terrain_color_at(surface, boundary_x, boundary_z - 1.0)
            };
            let far = if direction == 0.0 {
                terrain_color_at(surface, boundary_x + 160.0, boundary_z)
            } else if direction == 1.0 {
                terrain_color_at(surface, boundary_x - 160.0, boundary_z)
            } else {
                terrain_color_at(surface, boundary_x, boundary_z - 160.0)
            };
            let target = terrain_surface_color(surface);
            assert!(near.iter().all(|channel| (0.0..=1.0).contains(channel)));
            assert!(
                far.iter()
                    .zip(target)
                    .all(|(actual, expected)| { (actual - expected).abs() < 0.025 })
            );
        }

        let before = terrain_color_at(VehicleSurface::Sand, 650.0, 120.0);
        let after = terrain_color_at(VehicleSurface::Sand, 651.0, 120.0);
        assert!(before.iter().zip(after).all(|(a, b)| (a - b).abs() < 0.04));
    }

    #[test]
    fn vehicle_meshes_have_valid_finite_geometry() {
        for (vertices, indices) in [vehicle_body_data(), vehicle_wheel_data()] {
            assert!(!vertices.is_empty());
            assert!(valid_index_data(vertices.len(), &indices));
            assert!(vertices.iter().all(|vertex| {
                vertex
                    .position
                    .iter()
                    .chain(vertex.color.iter())
                    .all(|value| value.is_finite())
            }));
        }
    }

    #[test]
    fn vehicle_body_and_wheel_have_distinct_geometry() {
        let body = vehicle_body_data();
        let wheel = vehicle_wheel_data();
        assert!(body.0.len() > wheel.0.len());
        assert!(body.1.len() > wheel.1.len());
    }
}
