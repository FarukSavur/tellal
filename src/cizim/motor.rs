//! Kare tarifini ekran kartında çizer ve sonucu belleğe alır.

use super::cam;
use super::film::{self, Film};
use super::foto::{self, Foto};
use super::kare::{Bicimli, Kare, YaziTipi};
use super::yazi::{Agac, Kose};
use anyhow::{Context, Result, anyhow};
use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3, camera::rh::proj::directx as izdusum, camera::rh::view as gorus};
use std::collections::{BTreeMap, VecDeque};
use wgpu::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cikti {
    Rgba,
    Nv12,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Genel {
    vp: Mat4,
    ters: Mat4,
    isik_vp: Mat4,
    goz: [f32; 4],
    isik: [f32; 4],
    renk: [f32; 4],
    onceki: [f32; 4],
    ek: [f32; 4],
    efekt: [f32; 4],
    akis: [[f32; 4]; 4],
    siren: [f32; 4],
    film: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Ornek {
    yer: Mat4,
    renk: [f32; 4],
    ek: [f32; 4],
}

const HDR: TextureFormat = TextureFormat::Rgba16Float;
const DERIN: TextureFormat = TextureFormat::Depth32Float;
const SON: TextureFormat = TextureFormat::Rgba8Unorm;
const GOLGE: u32 = 2048;
const GENEL_ADIM: u64 = 512;
/// Bir karedeki en çok alt kare.
pub const ALT: usize = 8;
/// Ekran kartında aynı anda bekleyen kare.
const BEKLEYEN: usize = 3;
const KAT: usize = 5;

struct Hat {
    golge: RenderPipeline,
    duvar: RenderPipeline,
    harf: RenderPipeline,
    parcacik: RenderPipeline,
    cam: RenderPipeline,
    topla: RenderPipeline,
    kucult: RenderPipeline,
    buyut: RenderPipeline,
    son: RenderPipeline,
    yuv: ComputePipeline,
}

struct Okuma {
    tampon: Buffer,
    is: Option<SubmissionIndex>,
}

pub struct Motor {
    aygit: Device,
    kuyruk: Queue,
    pub ad: String,
    en: u32,
    boy: u32,
    cikti: Cikti,
    hat: Hat,
    agac: Agac,
    kose: Buffer,
    sira: Buffer,
    ornek: Buffer,
    parcacik: Buffer,
    cam: Buffer,
    genel: Buffer,
    golge_bg: BindGroup,
    ana_l: BindGroupLayout,
    ana_bg: BindGroup,
    foto_d: Texture,
    film_d: Texture,
    golge_v: TextureView,
    cok: TextureView,
    derin: TextureView,
    hdr: TextureView,
    eski: TextureView,
    eski_bg: BindGroup,
    toplam: TextureView,
    asagi: Vec<TextureView>,
    yukari: Vec<TextureView>,
    son: Texture,
    topla_bg: BindGroup,
    asagi_bg: Vec<BindGroup>,
    yukari_bg: Vec<BindGroup>,
    son_bg: BindGroup,
    yuv: Option<(Buffer, BindGroup)>,
    bos: Vec<Buffer>,
    yolda: VecDeque<Okuma>,
}

fn doku(d: &Device, en: u32, boy: u32, f: TextureFormat, ornek: u32, u: TextureUsages) -> Texture {
    d.create_texture(&TextureDescriptor {
        label: None,
        size: Extent3d { width: en.max(1), height: boy.max(1), depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: ornek,
        dimension: TextureDimension::D2,
        format: f,
        usage: TextureUsages::RENDER_ATTACHMENT | u,
        view_formats: &[],
        texture_binding_view_dimension: None,
    })
}

fn tampon(d: &Device, boy: u64, u: BufferUsages) -> Buffer {
    d.create_buffer(&BufferDescriptor {
        label: None,
        size: boy.max(16),
        usage: u,
        mapped_at_creation: false,
    })
}

/// Görsel katmanları; görsel yokken tek boş katman durur.
fn dizi_dokusu(d: &Device, en: u32, boy: u32, kat: u32, adet: u32) -> Texture {
    d.create_texture(&TextureDescriptor {
        label: None,
        size: Extent3d { width: en, height: boy, depth_or_array_layers: adet },
        mip_level_count: kat,
        sample_count: 1,
        dimension: TextureDimension::D2,
        format: TextureFormat::Rgba8UnormSrgb,
        usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    })
}

fn foto_dokusu(d: &Device, adet: u32) -> Texture {
    dizi_dokusu(d, foto::KENAR, foto::KENAR, foto::KENAR.ilog2() + 1, adet)
}

fn ana_bagla(d: &Device, l: &BindGroupLayout, genel: &Buffer, golge: &TextureView, foto: &Texture, film: &Texture) -> BindGroup {
    let kiyas = d.create_sampler(&SamplerDescriptor {
        mag_filter: FilterMode::Linear,
        min_filter: FilterMode::Linear,
        compare: Some(CompareFunction::LessEqual),
        ..Default::default()
    });
    let yumusak = d.create_sampler(&SamplerDescriptor {
        mag_filter: FilterMode::Linear,
        min_filter: FilterMode::Linear,
        mipmap_filter: MipmapFilterMode::Linear,
        anisotropy_clamp: 8,
        ..Default::default()
    });
    let [foto, film] = [foto, film].map(|t| {
        t.create_view(&TextureViewDescriptor { dimension: Some(TextureViewDimension::D2Array), ..Default::default() })
    });
    let e = |binding, resource| BindGroupEntry { binding, resource };
    d.create_bind_group(&BindGroupDescriptor {
        label: None,
        layout: l,
        entries: &[
            e(0, BindingResource::Buffer(BufferBinding {
                buffer: genel,
                offset: 0,
                size: std::num::NonZeroU64::new(size_of::<Genel>() as u64),
            })),
            e(1, BindingResource::TextureView(golge)),
            e(2, BindingResource::Sampler(&kiyas)),
            e(3, BindingResource::TextureView(&foto)),
            e(4, BindingResource::Sampler(&yumusak)),
            e(5, BindingResource::TextureView(&film)),
        ],
    })
}

impl Motor {
    pub fn yeni(en: u32, boy: u32, cikti: Cikti) -> Result<Self> {
        pollster::block_on(Self::kur(en, boy, cikti))
    }

    async fn kur(en: u32, boy: u32, cikti: Cikti) -> Result<Self> {
        let ornekleyici = Instance::new(InstanceDescriptor {
            backends: Backends::VULKAN,
            ..InstanceDescriptor::new_without_display_handle()
        });
        let kart = ornekleyici
            .request_adapter(&RequestAdapterOptions {
                power_preference: PowerPreference::HighPerformance,
                ..Default::default()
            })
            .await
            .map_err(|h| anyhow!("Ekran kartı bulunamadı: {h}"))?;
        let ad = kart.get_info().name;
        let (aygit, kuyruk) = kart
            .request_device(&DeviceDescriptor {
                required_limits: kart.limits(),
                ..Default::default()
            })
            .await
            .context("Ekran kartı açılamadı")?;
        let d = &aygit;

        let sahne = d.create_shader_module(include_wgsl!("golge.wgsl"));
        let sonra = d.create_shader_module(include_wgsl!("son.wgsl"));
        let yuv_m = d.create_shader_module(include_wgsl!("yuv.wgsl"));

        let genel_g = BindGroupLayoutEntry {
            binding: 0,
            visibility: ShaderStages::VERTEX_FRAGMENT,
            ty: BindingType::Buffer {
                ty: BufferBindingType::Uniform,
                has_dynamic_offset: true,
                min_binding_size: None,
            },
            count: None,
        };
        let doku_g = |binding, sample_type| BindGroupLayoutEntry {
            binding,
            visibility: ShaderStages::FRAGMENT | ShaderStages::COMPUTE,
            ty: BindingType::Texture {
                sample_type,
                view_dimension: TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let suzgec = TextureSampleType::Float { filterable: true };
        let ornekle_g = |binding, t| BindGroupLayoutEntry {
            binding,
            visibility: ShaderStages::FRAGMENT,
            ty: BindingType::Sampler(t),
            count: None,
        };
        let duzen = |g: &[BindGroupLayoutEntry]| {
            d.create_bind_group_layout(&BindGroupLayoutDescriptor { label: None, entries: g })
        };
        let golge_l = duzen(&[genel_g]);
        let ana_l = duzen(&[
            genel_g,
            doku_g(1, TextureSampleType::Depth),
            ornekle_g(2, SamplerBindingType::Comparison),
            BindGroupLayoutEntry {
                ty: BindingType::Texture {
                    sample_type: suzgec,
                    view_dimension: TextureViewDimension::D2Array,
                    multisampled: false,
                },
                ..doku_g(3, suzgec)
            },
            ornekle_g(4, SamplerBindingType::Filtering),
            BindGroupLayoutEntry {
                ty: BindingType::Texture {
                    sample_type: suzgec,
                    view_dimension: TextureViewDimension::D2Array,
                    multisampled: false,
                },
                ..doku_g(5, suzgec)
            },
        ]);
        let son_l = duzen(&[
            doku_g(0, suzgec),
            doku_g(1, suzgec),
            doku_g(2, suzgec),
            ornekle_g(3, SamplerBindingType::Filtering),
            BindGroupLayoutEntry {
                binding: 4,
                ty: BindingType::Buffer {
                    ty: BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                ..genel_g
            },
        ]);
        let yuv_l = duzen(&[
            doku_g(0, suzgec),
            BindGroupLayoutEntry {
                binding: 1,
                visibility: ShaderStages::COMPUTE,
                ty: BindingType::Buffer {
                    ty: BufferBindingType::Storage { read_only: false },
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
        ]);
        let yol = |l: &BindGroupLayout| {
            d.create_pipeline_layout(&PipelineLayoutDescriptor {
                label: None,
                bind_group_layouts: &[Some(l)],
                immediate_size: 0,
            })
        };
        let (golge_y, ana_y, son_y, yuv_y) = (yol(&golge_l), yol(&ana_l), yol(&son_l), yol(&yuv_l));

        let kose_n = vertex_attr_array![0 => Float32x3, 1 => Float32x3];
        let ornek_n = vertex_attr_array![2 => Float32x4, 3 => Float32x4, 4 => Float32x4,
            5 => Float32x4, 6 => Float32x4, 7 => Float32x4];
        let par_n = vertex_attr_array![0 => Float32x4, 1 => Float32x4];
        let harf_b = [
            Some(VertexBufferLayout {
                array_stride: size_of::<Kose>() as u64,
                step_mode: VertexStepMode::Vertex,
                attributes: &kose_n,
            }),
            Some(VertexBufferLayout {
                array_stride: size_of::<Ornek>() as u64,
                step_mode: VertexStepMode::Instance,
                attributes: &ornek_n,
            }),
        ];
        let par_b = [Some(VertexBufferLayout {
            array_stride: 32,
            step_mode: VertexStepMode::Instance,
            attributes: &par_n,
        })];
        let cam_b = [Some(VertexBufferLayout {
            array_stride: size_of::<cam::Kose>() as u64,
            step_mode: VertexStepMode::Vertex,
            attributes: &par_n,
        })];
        struct Tarif<'a> {
            yol: &'a PipelineLayout,
            modul: &'a ShaderModule,
            kose: &'a str,
            piksel: Option<&'a str>,
            tamponlar: &'a [Option<VertexBufferLayout<'a>>],
            hedef: TextureFormat,
            karisim: Option<BlendState>,
            maske: ColorWrites,
            /// (yazar mı, karşılaştırma)
            derin: Option<(bool, CompareFunction)>,
            ornek: u32,
        }
        let hat = |t: Tarif| {
            let hedef = [Some(ColorTargetState {
                format: t.hedef,
                blend: t.karisim,
                write_mask: t.maske,
            })];
            d.create_render_pipeline(&RenderPipelineDescriptor {
                label: Some(t.kose),
                layout: Some(t.yol),
                vertex: VertexState {
                    module: t.modul,
                    entry_point: Some(t.kose),
                    compilation_options: Default::default(),
                    buffers: t.tamponlar,
                },
                primitive: PrimitiveState::default(),
                depth_stencil: t.derin.map(|(yaz, k)| DepthStencilState {
                    format: DERIN,
                    depth_write_enabled: Some(yaz),
                    depth_compare: Some(k),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: MultisampleState { count: t.ornek, ..Default::default() },
                fragment: t.piksel.map(|p| FragmentState {
                    module: t.modul,
                    entry_point: Some(p),
                    compilation_options: Default::default(),
                    targets: &hedef,
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let arti = |src| {
            let b = BlendComponent {
                src_factor: src,
                dst_factor: BlendFactor::One,
                operation: BlendOperation::Add,
            };
            Some(BlendState { color: b, alpha: b })
        };
        let ana = |kose, piksel, tamponlar, karisim, maske, derin| {
            hat(Tarif {
                yol: &ana_y,
                modul: &sahne,
                kose,
                piksel: Some(piksel),
                tamponlar,
                hedef: HDR,
                karisim,
                maske,
                derin: Some(derin),
                ornek: 4,
            })
        };
        let tam = |piksel, hedef, karisim| {
            hat(Tarif {
                yol: &son_y,
                modul: &sonra,
                kose: "tam_k",
                piksel: Some(piksel),
                tamponlar: &[],
                hedef,
                karisim,
                maske: ColorWrites::ALL,
                derin: None,
                ornek: 1,
            })
        };
        let hat = Hat {
            golge: hat(Tarif {
                yol: &golge_y,
                modul: &sahne,
                kose: "golge_k",
                piksel: None,
                tamponlar: &harf_b,
                hedef: HDR,
                karisim: None,
                maske: ColorWrites::ALL,
                derin: Some((true, CompareFunction::Less)),
                ornek: 1,
            }),
            duvar: ana("tam_k", "duvar_p", &[], None, ColorWrites::ALL, (false, CompareFunction::Always)),
            harf: ana("harf_k", "harf_p", &harf_b, None, ColorWrites::ALL, (true, CompareFunction::Less)),
            parcacik: ana(
                "par_k",
                "par_p",
                &par_b,
                arti(BlendFactor::One),
                ColorWrites::COLOR,
                (false, CompareFunction::Less),
            ),
            cam: hat(Tarif {
                yol: &son_y,
                modul: &sonra,
                kose: "cam_k",
                piksel: Some("cam_p"),
                tamponlar: &cam_b,
                hedef: HDR,
                karisim: None,
                maske: ColorWrites::ALL,
                derin: Some((false, CompareFunction::Always)),
                ornek: 4,
            }),
            topla: tam("kopya_p", HDR, arti(BlendFactor::Constant)),
            kucult: tam("kucult_p", HDR, None),
            buyut: tam("buyut_p", HDR, None),
            son: tam("son_p", SON, None),
            yuv: d.create_compute_pipeline(&ComputePipelineDescriptor {
                label: None,
                layout: Some(&yuv_y),
                module: &yuv_m,
                entry_point: Some("cevir"),
                compilation_options: Default::default(),
                cache: None,
            }),
        };

        let v = |t: &Texture| t.create_view(&Default::default());
        let oku = TextureUsages::TEXTURE_BINDING;
        let yok = TextureUsages::empty();
        let golge_v = v(&doku(d, GOLGE, GOLGE, DERIN, 1, oku));
        let cok = v(&doku(d, en, boy, HDR, 4, yok));
        let derin = v(&doku(d, en, boy, DERIN, 4, yok));
        let hdr = v(&doku(d, en, boy, HDR, 1, oku));
        let eski = v(&doku(d, en, boy, HDR, 1, oku));
        let toplam = v(&doku(d, en, boy, HDR, 1, oku));
        // Bulanıklık her çözünürlükte aynı görünsün diye katlar kısa kenara göre kurulur.
        let kisa = en.min(boy) as f32;
        let kat = |i: usize| {
            let o = 540.0 / kisa / (1 << i) as f32;
            v(&doku(d, (en as f32 * o) as u32, (boy as f32 * o) as u32, HDR, 1, oku))
        };
        let asagi: Vec<_> = (0..KAT).map(kat).collect();
        let yukari: Vec<_> = (0..KAT - 1).map(kat).collect();
        let son = doku(d, en, boy, SON, 1, oku | TextureUsages::COPY_SRC);
        let son_v = v(&son);

        let genel = tampon(
            d,
            GENEL_ADIM * (ALT as u64 + 1),
            BufferUsages::UNIFORM | BufferUsages::COPY_DST,
        );
        let genel_b = |binding| BindGroupEntry {
            binding,
            resource: BindingResource::Buffer(BufferBinding {
                buffer: &genel,
                offset: 0,
                size: std::num::NonZeroU64::new(size_of::<Genel>() as u64),
            }),
        };
        let duz = d.create_sampler(&SamplerDescriptor {
            mag_filter: FilterMode::Linear,
            min_filter: FilterMode::Linear,
            ..Default::default()
        });
        let bag = |layout, entries: &[BindGroupEntry]| {
            d.create_bind_group(&BindGroupDescriptor { label: None, layout, entries })
        };
        let gorunum = |binding, t| BindGroupEntry { binding, resource: BindingResource::TextureView(t) };
        let golge_bg = bag(&golge_l, &[genel_b(0)]);
        let (foto_d, film_d) = (foto_dokusu(d, 1), dizi_dokusu(d, film::EN, film::BOY, 1, 1));
        let ana_bg = ana_bagla(d, &ana_l, &genel, &golge_v, &foto_d, &film_d);
        let uclu = |a, b, c| {
            bag(
                &son_l,
                &[
                    gorunum(0, a),
                    gorunum(1, b),
                    gorunum(2, c),
                    BindGroupEntry { binding: 3, resource: BindingResource::Sampler(&duz) },
                    genel_b(4),
                ],
            )
        };
        let eski_bg = uclu(&eski, &eski, &eski);
        let topla_bg = uclu(&hdr, &hdr, &hdr);
        let asagi_bg = (0..KAT)
            .map(|i| {
                let k = if i == 0 { &toplam } else { &asagi[i - 1] };
                uclu(k, k, k)
            })
            .collect();
        // yukari[i], bir alt katın yumuşatılmışını kendi katına katar.
        let yukari_bg = (0..KAT - 1)
            .map(|i| {
                let alt = if i == KAT - 2 { &asagi[KAT - 1] } else { &yukari[i + 1] };
                uclu(&asagi[i], alt, alt)
            })
            .collect();
        let son_bg = uclu(&toplam, &yukari[1], &yukari[2]);
        let nv12 = (en * boy * 3 / 2) as u64;
        let yuv = (cikti == Cikti::Nv12).then(|| {
            let t = tampon(d, nv12, BufferUsages::STORAGE | BufferUsages::COPY_SRC);
            let b = bag(
                &yuv_l,
                &[gorunum(0, &son_v), BindGroupEntry { binding: 1, resource: t.as_entire_binding() }],
            );
            (t, b)
        });
        let okuma = match cikti {
            Cikti::Nv12 => nv12,
            Cikti::Rgba => (satir(en) * boy) as u64,
        };
        let bos = (0..BEKLEYEN)
            .map(|_| tampon(d, okuma, BufferUsages::MAP_READ | BufferUsages::COPY_DST))
            .collect();
        let bos_t = |u| tampon(d, 16, u | BufferUsages::COPY_DST);
        Ok(Self {
            kose: bos_t(BufferUsages::VERTEX),
            sira: bos_t(BufferUsages::INDEX),
            ornek: bos_t(BufferUsages::VERTEX),
            parcacik: bos_t(BufferUsages::VERTEX),
            cam: bos_t(BufferUsages::VERTEX),
            agac: Agac::default(),
            yolda: VecDeque::new(),
            aygit,
            kuyruk,
            ad,
            en,
            boy,
            cikti,
            hat,
            genel,
            golge_bg,
            ana_l,
            ana_bg,
            foto_d,
            film_d,
            golge_v,
            cok,
            derin,
            hdr,
            eski,
            eski_bg,
            toplam,
            asagi,
            yukari,
            son,
            topla_bg,
            asagi_bg,
            yukari_bg,
            son_bg,
            yuv,
            bos,
        })
    }

    /// Karelerdeki `YaziTipi::Foto` sıraları bu listeyi gösterir. Çizimden önce bir kez verilir.
    pub fn fotolar(&mut self, f: &[Foto]) {
        if f.is_empty() {
            return;
        }
        let t = foto_dokusu(&self.aygit, f.len() as u32);
        for (i, f) in f.iter().enumerate() {
            for (kat, veri) in f.katlar.iter().enumerate() {
                let boy = foto::KENAR >> kat;
                self.kuyruk.write_texture(
                    TexelCopyTextureInfo {
                        texture: &t,
                        mip_level: kat as u32,
                        origin: Origin3d { x: 0, y: 0, z: i as u32 },
                        aspect: TextureAspect::All,
                    },
                    veri,
                    TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(boy * 4), rows_per_image: None },
                    Extent3d { width: boy, height: boy, depth_or_array_layers: 1 },
                );
            }
            self.agac.koy(Bicimli { harf: '1', yazi: YaziTipi::Foto(i as u16), cizgi: false }, f.ag.clone());
        }
        self.aglari_yukle();
        self.foto_d = t;
        self.bagla();
    }

    /// `Duvar::film` sıraları bu listeyi gösterir. Çizimden önce bir kez verilir.
    pub fn filmler(&mut self, f: &[Film]) {
        if f.is_empty() {
            return;
        }
        assert!(f.len() <= film::EN_COK);
        let t = dizi_dokusu(&self.aygit, film::EN, film::BOY, 1, f.len() as u32 * film::KARE);
        for (i, f) in f.iter().enumerate() {
            self.kuyruk.write_texture(
                TexelCopyTextureInfo {
                    texture: &t,
                    mip_level: 0,
                    origin: Origin3d { x: 0, y: 0, z: i as u32 * film::KARE },
                    aspect: TextureAspect::All,
                },
                &f.0,
                TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(film::EN * 4), rows_per_image: Some(film::BOY) },
                Extent3d { width: film::EN, height: film::BOY, depth_or_array_layers: film::KARE },
            );
        }
        self.film_d = t;
        self.bagla();
    }

    fn bagla(&mut self) {
        self.ana_bg = ana_bagla(&self.aygit, &self.ana_l, &self.genel, &self.golge_v, &self.foto_d, &self.film_d);
    }

    fn aglari_yukle(&mut self) {
        let ag = &self.agac.ag;
        self.kose = self.yukle(bytemuck::cast_slice(&ag.koseler), BufferUsages::VERTEX);
        self.sira = self.yukle(bytemuck::cast_slice(&ag.sira), BufferUsages::INDEX);
    }

    fn genel(&self, k: &Kare) -> Genel {
        let en = self.en as f32 / self.boy as f32;
        let bak = gorus::look_at_mat4(
            k.kamera.goz,
            k.kamera.hedef,
            Vec3::new(k.kamera.donus.sin(), k.kamera.donus.cos(), 0.0),
        );
        let vp = izdusum::perspective(k.kamera.aci, en, 0.1, 200.0) * bak;
        let l = k.isik_yonu.normalize();
        let isik_vp = izdusum::orthographic(-16.0, 16.0, -16.0, 16.0, 1.0, 80.0)
            * gorus::look_at_mat4(l * 40.0, Vec3::ZERO, Vec3::Y);
        let d = &k.duvar;
        Genel {
            vp,
            ters: vp.inverse(),
            isik_vp,
            goz: k.kamera.goz.extend(1.0).into(),
            isik: l.extend(0.0).into(),
            renk: d.renk.extend(d.gecis).into(),
            onceki: d.onceki.extend(d.desen as f32).into(),
            ek: [d.faz, d.z, en, k.an.fract()],
            efekt: [k.efekt.parlama, k.efekt.renk_kayma, k.efekt.karartma, k.efekt.bozulma],
            akis: [d.akis[0], d.akis[1], d.onceki_akis[0], d.onceki_akis[1]].map(|r| r.extend(0.0).into()),
            siren: [k.efekt.siren[0], k.efekt.siren[1], 0.0, 0.0],
            film: {
                let taban = |f: Option<u16>| f.map_or(-1.0, |f| (u32::from(f) * film::KARE) as f32);
                [taban(d.film), taban(d.onceki_film), film::konum(d.faz), taban(d.harf_filmi)]
            },
        }
    }

    /// Alt kareleri çizip ortalar. Sonuç birkaç çağrı geriden gelir; sıra korunur.
    pub fn ciz(&mut self, alt: &[Kare]) -> Result<Option<Vec<u8>>> {
        assert!(!alt.is_empty() && alt.len() <= ALT);
        let onceki = if self.bos.is_empty() { self.al()? } else { None };

        let mut buyudu = false;
        // Kırılma varsa donmuş kare önce, son sıradaki ayar bölümüyle çizilir.
        let donmus = alt.iter().find_map(|k| k.kirik.as_ref()).map(|k| k.eski.clone());
        let sirali: Vec<(usize, &Kare)> =
            donmus.iter().map(|k| (ALT, &**k)).chain(alt.iter().enumerate()).collect();
        for h in sirali.iter().flat_map(|(_, k)| &k.harfler) {
            buyudu |= self.agac.ekle(h.ag);
        }
        if buyudu {
            self.aglari_yukle();
        }
        let mut ornekler: Vec<Ornek> = Vec::new();
        let mut parcaciklar: Vec<[[f32; 4]; 2]> = Vec::new();
        // Her alt karede: harf kümeleri ve parçacık aralığı.
        let mut isler: Vec<(Vec<(Bicimli, std::ops::Range<u32>)>, std::ops::Range<u32>)> = Vec::new();
        let mut camlar: Vec<cam::Kose> = Vec::new();
        let mut cam_yeri: Vec<std::ops::Range<u32>> = Vec::new();
        let oran = self.en as f32 / self.boy as f32;
        for (i, k) in sirali.iter().copied() {
            let ilk = camlar.len() as u32;
            if let (Some(c), true) = (&k.kirik, i < ALT) {
                camlar.extend(cam::uret(c.t, c.merkez, oran, c.tohum));
            }
            cam_yeri.push(ilk..camlar.len() as u32);
            let g = self.genel(k);
            self.kuyruk.write_buffer(&self.genel, GENEL_ADIM * i as u64, bytemuck::bytes_of(&g));
            let mut kume: BTreeMap<Bicimli, Vec<Ornek>> = BTreeMap::new();
            for h in &k.harfler {
                kume.entry(h.ag).or_default().push(Ornek {
                    yer: h.yer,
                    renk: h.renk.extend(h.isik).into(),
                    ek: [
                        h.bulanik,
                        if let YaziTipi::Foto(no) = h.ag.yazi { f32::from(no) + 1.0 } else { 0.0 },
                        h.sol,
                        f32::from(u8::from(h.duz)),
                    ],
                });
            }
            let harfler = kume
                .into_iter()
                .map(|(b, o)| {
                    let ilk = ornekler.len() as u32;
                    ornekler.extend(o);
                    (b, ilk..ornekler.len() as u32)
                })
                .collect();
            let ilk = parcaciklar.len() as u32;
            parcaciklar.extend(
                k.parcaciklar.iter().map(|p| [p.yer.extend(p.boy).into(), p.renk.extend(0.0).into()]),
            );
            isler.push((harfler, ilk..parcaciklar.len() as u32));
        }
        self.ornek = self.sigdir(self.ornek.clone(), bytemuck::cast_slice(&ornekler));
        self.parcacik = self.sigdir(self.parcacik.clone(), bytemuck::cast_slice(&parcaciklar));

        self.cam = self.sigdir(self.cam.clone(), bytemuck::cast_slice(&camlar));

        let mut e = self.aygit.create_command_encoder(&Default::default());
        for (n, (harfler, par)) in isler.iter().enumerate() {
            let i = sirali[n].0;
            let kay = [(GENEL_ADIM * i as u64) as u32];
            let harfleri_ciz = |p: &mut RenderPass| {
                p.set_vertex_buffer(0, self.kose.slice(..));
                p.set_vertex_buffer(1, self.ornek.slice(..));
                p.set_index_buffer(self.sira.slice(..), IndexFormat::Uint32);
                for (b, o) in harfler {
                    p.draw_indexed(self.agac.yerler[b].clone(), 0, o.clone());
                }
            };
            {
                let mut p = e.begin_render_pass(&RenderPassDescriptor {
                    depth_stencil_attachment: Some(derinlik(&self.golge_v, StoreOp::Store)),
                    ..Default::default()
                });
                p.set_pipeline(&self.hat.golge);
                p.set_bind_group(0, &self.golge_bg, &kay);
                harfleri_ciz(&mut p);
            }
            {
                let mut p = e.begin_render_pass(&RenderPassDescriptor {
                    color_attachments: &[Some(RenderPassColorAttachment {
                        view: &self.cok,
                        depth_slice: None,
                        resolve_target: Some(if i == ALT { &self.eski } else { &self.hdr }),
                        ops: Operations { load: LoadOp::Clear(Color::BLACK), store: StoreOp::Discard },
                    })],
                    depth_stencil_attachment: Some(derinlik(&self.derin, StoreOp::Discard)),
                    ..Default::default()
                });
                p.set_bind_group(0, &self.ana_bg, &kay);
                p.set_pipeline(&self.hat.duvar);
                p.draw(0..3, 0..1);
                p.set_pipeline(&self.hat.harf);
                harfleri_ciz(&mut p);
                if !par.is_empty() {
                    p.set_pipeline(&self.hat.parcacik);
                    p.set_vertex_buffer(0, self.parcacik.slice(..));
                    p.draw(0..6, par.clone());
                }
                if !cam_yeri[n].is_empty() {
                    p.set_pipeline(&self.hat.cam);
                    p.set_bind_group(0, &self.eski_bg, &[]);
                    p.set_vertex_buffer(0, self.cam.slice(..));
                    p.draw(cam_yeri[n].clone(), 0..1);
                }
            }
            if i == ALT {
                continue;
            }
            let yuk = if i == 0 { LoadOp::Clear(Color::TRANSPARENT) } else { LoadOp::Load };
            let mut p = tam_gecis(&mut e, &self.toplam, yuk);
            let w = 1.0 / alt.len() as f64;
            p.set_blend_constant(Color { r: w, g: w, b: w, a: w });
            p.set_pipeline(&self.hat.topla);
            p.set_bind_group(0, &self.topla_bg, &[]);
            p.draw(0..3, 0..1);
        }
        let mut tam = |hedef: &TextureView, hat: &RenderPipeline, bag: &BindGroup| {
            let mut p = tam_gecis(&mut e, hedef, LoadOp::Clear(Color::BLACK));
            p.set_pipeline(hat);
            p.set_bind_group(0, bag, &[]);
            p.draw(0..3, 0..1);
        };
        for i in 0..KAT {
            tam(&self.asagi[i], &self.hat.kucult, &self.asagi_bg[i]);
        }
        for i in (0..KAT - 1).rev() {
            tam(&self.yukari[i], &self.hat.buyut, &self.yukari_bg[i]);
        }
        tam(&self.son.create_view(&Default::default()), &self.hat.son, &self.son_bg);

        let okuma = self.bos.pop().context("boş tampon yok")?;
        if let Some((t, b)) = &self.yuv {
            {
                let mut p = e.begin_compute_pass(&Default::default());
                p.set_pipeline(&self.hat.yuv);
                p.set_bind_group(0, b, &[]);
                p.dispatch_workgroups((self.en / 4).div_ceil(8), (self.boy / 2).div_ceil(8), 1);
            }
            e.copy_buffer_to_buffer(t, 0, &okuma, 0, okuma.size());
        } else {
            e.copy_texture_to_buffer(
                self.son.as_image_copy(),
                TexelCopyBufferInfo {
                    buffer: &okuma,
                    layout: TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(satir(self.en)),
                        rows_per_image: None,
                    },
                },
                Extent3d { width: self.en, height: self.boy, depth_or_array_layers: 1 },
            );
        }
        let is = self.kuyruk.submit([e.finish()]);
        okuma.map_async(MapMode::Read, .., |_| ());
        self.yolda.push_back(Okuma { tampon: okuma, is });
        Ok(onceki)
    }

    /// Yoldaki en eski kareyi bekleyip alır.
    pub fn al(&mut self) -> Result<Option<Vec<u8>>> {
        let Some(o) = self.yolda.pop_front() else { return Ok(None) };
        self.aygit
            .poll(PollType::Wait { submission_index: o.is, timeout: None })
            .map_err(|h| anyhow!("Ekran kartı yanıt vermedi: {h}"))?;
        let veri = {
            let g = o.tampon.get_mapped_range(..).map_err(|h| anyhow!("Kare okunamadı: {h}"))?;
            match self.cikti {
                Cikti::Nv12 => g.to_vec(),
                Cikti::Rgba => g
                    .chunks_exact(satir(self.en) as usize)
                    .flat_map(|s| &s[..self.en as usize * 4])
                    .copied()
                    .collect(),
            }
        };
        o.tampon.unmap();
        self.bos.push(o.tampon);
        Ok(Some(veri))
    }

    /// Tek kareyi hemen çizer.
    pub fn hemen(&mut self, alt: &[Kare]) -> Result<Vec<u8>> {
        while self.al()?.is_some() {}
        self.ciz(alt)?;
        self.al()?.context("kare gelmedi")
    }

    fn yukle(&self, veri: &[u8], u: BufferUsages) -> Buffer {
        let t = tampon(&self.aygit, veri.len() as u64, u | BufferUsages::COPY_DST);
        self.kuyruk.write_buffer(&t, 0, veri);
        t
    }

    /// Veri sığmıyorsa daha büyük tampon açar.
    fn sigdir(&self, t: Buffer, veri: &[u8]) -> Buffer {
        let t = if t.size() < veri.len() as u64 {
            tampon(
                &self.aygit,
                (veri.len() as u64).next_power_of_two(),
                BufferUsages::VERTEX | BufferUsages::COPY_DST,
            )
        } else {
            t
        };
        self.kuyruk.write_buffer(&t, 0, veri);
        t
    }
}

fn satir(en: u32) -> u32 {
    (en * 4).next_multiple_of(COPY_BYTES_PER_ROW_ALIGNMENT)
}

fn derinlik(view: &TextureView, store: StoreOp) -> RenderPassDepthStencilAttachment<'_> {
    RenderPassDepthStencilAttachment {
        view,
        depth_ops: Some(Operations { load: LoadOp::Clear(1.0), store }),
        stencil_ops: None,
    }
}

fn tam_gecis<'a>(e: &'a mut CommandEncoder, v: &TextureView, load: LoadOp<Color>) -> RenderPass<'a> {
    e.begin_render_pass(&RenderPassDescriptor {
        color_attachments: &[Some(RenderPassColorAttachment {
            view: v,
            depth_slice: None,
            resolve_target: None,
            ops: Operations { load, store: StoreOp::Store },
        })],
        ..Default::default()
    })
}

#[cfg(test)]
mod testler {
    use super::*;
    use crate::cizim::kare::*;
    use glam::Quat;

    fn kare(harfler: Vec<HarfCiz>) -> Kare {
        Kare {
            kamera: Kamera { goz: Vec3::Z * 15.86, hedef: Vec3::ZERO, donus: 0.0, aci: 0.6109 },
            isik_yonu: Vec3::new(-0.4, 0.7, 1.0),
            duvar: Duvar {
                renk: Vec3::new(0.02, 0.2, 0.3),
                onceki: Vec3::ZERO,
                akis: [Vec3::new(0.02, 0.2, 0.3); 2],
                onceki_akis: [Vec3::ZERO; 2],
                gecis: 1.0,
                film: None,
                onceki_film: None,
                harf_filmi: None,
                desen: 0,
                faz: 0.0,
                z: -2.5,
            },
            harfler,
            parcaciklar: vec![],
            efekt: Efekt::default(),
            kirik: None,
            an: 0.0,
        }
    }

    fn harf() -> HarfCiz {
        HarfCiz {
            ag: Bicimli { harf: 'İ', yazi: YaziTipi::Bebas, cizgi: false },
            yer: Mat4::from_scale_rotation_translation(Vec3::new(5.0, 5.0, 2.0), Quat::IDENTITY, Vec3::ZERO),
            renk: Vec3::new(1.0, 0.7, 0.0),
            isik: 0.0,
            bulanik: 0.0,
            sol: 0.0,
            duz: false,
        }
    }

    fn orta(v: &[u8], en: usize, boy: usize) -> [u8; 3] {
        let i = (boy / 2 * en + en / 2) * 4;
        [v[i], v[i + 1], v[i + 2]]
    }

    #[test]
    fn harf_duvar_ve_cam() {
        let mut m = Motor::yeni(640, 360, Cikti::Rgba).unwrap();
        let bos = m.hemen(&[kare(vec![])]).unwrap();
        assert_eq!(bos.len(), 640 * 360 * 4);
        let d = orta(&bos, 640, 360);
        assert!(d[2] > d[0] + 40, "duvar mavi olmalı: {d:?}");
        let dolu = m.hemen(&[kare(vec![harf()])]).unwrap();
        let h = orta(&dolu, 640, 360);
        assert!(h[0] > 200 && h[2] < 110, "harf sarı olmalı: {h:?}");
        assert_eq!(dolu, m.hemen(&[kare(vec![harf()])]).unwrap());
        // Kırılmanın başında eski kare, sonunda yeni kare görünür.
        let kir = |t| Kare {
            kirik: Some(Kirik {
                eski: kare(vec![harf()]).into(),
                t,
                merkez: glam::Vec2::new(0.5, 0.3),
                tohum: 3,
            }),
            ..kare(vec![])
        };
        let bas = orta(&m.hemen(&[kir(0.0)]).unwrap(), 640, 360);
        assert!(bas[0] > 180, "eski kare görünmeli: {bas:?}");
        let son = orta(&m.hemen(&[kir(1.29)]).unwrap(), 640, 360);
        assert!(son[2] > son[0] + 40, "yeni kare görünmeli: {son:?}");
    }

    #[test]
    fn her_foto_ve_film_kendi_katmaninda() {
        let mut m = Motor::yeni(320, 180, Cikti::Rgba).unwrap();
        let renkler: [[u8; 4]; 4] = [[230, 20, 20, 255], [20, 200, 20, 255], [20, 20, 230, 255], [220, 210, 20, 255]];
        let taban = Foto::yeni(&foto::ornek_png()).unwrap();
        let fotolar: Vec<Foto> = renkler
            .iter()
            .map(|r| Foto { katlar: taban.katlar.iter().map(|k| r.repeat(k.len() / 4)).collect(), ..taban.clone() })
            .collect();
        m.fotolar(&fotolar);
        let filmler: Vec<Film> =
            renkler.iter().map(|r| Film(r.repeat((film::EN * film::BOY * film::KARE) as usize))).collect();
        m.filmler(&filmler);
        let baskin = |p: [u8; 3]| [p[0] > 110, p[1] > 110, p[2] > 110];
        for (i, r) in renkler.iter().enumerate() {
            let mut h = harf();
            h.ag = Bicimli { harf: '1', yazi: YaziTipi::Foto(i as u16), cizgi: false };
            // Halkanın sağ kolu görüntünün ortasına gelir.
            h.yer = Mat4::from_translation(Vec3::new(-3.6, 0.0, 0.0)) * Mat4::from_scale(Vec3::new(10.0, 10.0, 1.0));
            h.renk = Vec3::splat(0.9);
            let p = orta(&m.hemen(&[kare(vec![h])]).unwrap(), 320, 180);
            assert_eq!(baskin(p), [r[0], r[1], r[2]].map(|k| k > 110), "foto {i}: {p:?}");
            let mut k = kare(vec![]);
            (k.duvar.renk, k.duvar.akis) = (Vec3::splat(0.2), [Vec3::splat(0.2); 2]);
            let duz = orta(&m.hemen(&[k.clone()]).unwrap(), 320, 180);
            k.duvar.film = Some(i as u16);
            let p = orta(&m.hemen(&[k]).unwrap(), 320, 180);
            let en_cok = |q: [u8; 3]| (0..3).max_by_key(|&j| q[j]).unwrap();
            assert_eq!(en_cok(p), en_cok([r[0], r[1], r[2]]), "film {i}: {p:?} {duz:?}");
        }
    }

    #[test]
    fn nv12_boyu_ve_sira() {
        let mut m = Motor::yeni(360, 640, Cikti::Nv12).unwrap();
        let mut gelen = 0;
        for i in 0..7 {
            let k = if i % 2 == 0 { kare(vec![harf()]) } else { kare(vec![]) };
            gelen += usize::from(m.ciz(&[k.clone(), k]).unwrap().is_some());
        }
        let mut son = Vec::new();
        while let Some(v) = m.al().unwrap() {
            gelen += 1;
            son = v;
        }
        assert_eq!((gelen, son.len()), (7, 360 * 640 * 3 / 2));
        assert!(son[320 * 360 + 180] > 130, "son kare harfli olmalı");
    }
}
