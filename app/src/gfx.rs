// Direct3D 11: устройство, текстуры, буферы, окно вывода.
use windows::{core::*, Win32::{Foundation::*, Graphics::{Direct3D::*, Direct3D11::*, Dxgi::{Common::*, *}}}};
pub type Srv = ID3D11ShaderResourceView;
pub type Rtv = ID3D11RenderTargetView;
pub type Dsv = ID3D11DepthStencilView;
// всё остальное рисование видит только эти имена. У Mac под ними OpenGL, смотри gl.rs
pub type Buf = ID3D11Buffer; pub type Vs = ID3D11VertexShader; pub type Ps = ID3D11PixelShader; pub type Cs = ID3D11ComputeShader; pub type Il = ID3D11InputLayout; pub type Sam = ID3D11SamplerState; pub type Rs = ID3D11RasterizerState; pub type Ds = ID3D11DepthStencilState; pub type Gr<T> = Result<T>;
pub const HDR: DXGI_FORMAT = DXGI_FORMAT_R16G16B16A16_FLOAT; pub const RGBA8: DXGI_FORMAT = DXGI_FORMAT_R8G8B8A8_UNORM; pub const BGRA8: DXGI_FORMAT = DXGI_FORMAT_B8G8R8A8_UNORM; pub const R8: DXGI_FORMAT = DXGI_FORMAT_R8_UNORM; pub const R32U: DXGI_FORMAT = DXGI_FORMAT_R32_UINT; pub const RGBA32F: DXGI_FORMAT = DXGI_FORMAT_R32G32B32A32_FLOAT;
#[derive(Clone, Copy, PartialEq)] pub enum Pick { Blocks, Shade, Smooth, Repeat, Sharp }
// список граней, которые видно с места. Его собирает сама видеокарта
pub struct Seen { mask: ID3D11UnorderedAccessView, idx: (Buf, ID3D11UnorderedAccessView), args: (Buf, ID3D11UnorderedAccessView), pub ok: bool }
#[macro_export] macro_rules! cso { ($n:literal) => { include_bytes!(concat!(env!("OUT_DIR"), "/", $n, ".cso")) }; }

#[derive(Clone)] pub struct Tex { pub t: ID3D11Texture2D, pub srv: Option<Srv>, pub rtv: Option<Rtv>, pub w: u32, pub h: u32 }
pub struct Gfx { pub dev: ID3D11Device, pub ctx: ID3D11DeviceContext, pub name: String, pub vram: u64, sc: Option<IDXGISwapChain1>, bb: Option<Rtv>, pub size: (u32, u32) }

impl Gfx {
    // want: номер видеокарты для проверок, иначе самая мощная. Нет ни одной подходящей, рисует процессор
    pub fn new(want: Option<u32>) -> Result<Gfx> { unsafe {
        let f: IDXGIFactory1 = CreateDXGIFactory1()?; let mut list: Vec<IDXGIAdapter1> = vec![];
        if let Some(n) = want { if n < 90 { list.push(f.EnumAdapters1(n)?); } }
        else { if let Ok(f6) = f.cast::<IDXGIFactory6>() { let mut i = 0; while let Ok(a) = f6.EnumAdapterByGpuPreference::<IDXGIAdapter1>(i, DXGI_GPU_PREFERENCE_HIGH_PERFORMANCE) { list.push(a); i += 1; } } else { let mut i = 0; while let Ok(a) = f.EnumAdapters1(i) { list.push(a); i += 1; } } }
        let flags = D3D11_CREATE_DEVICE_PREVENT_INTERNAL_THREADING_OPTIMIZATIONS | D3D11_CREATE_DEVICE_BGRA_SUPPORT;
        let make = |a: Option<&IDXGIAdapter1>| -> Result<(ID3D11Device, ID3D11DeviceContext)> { let (mut d, mut c) = (None, None); let b: Option<IDXGIAdapter> = a.and_then(|a| a.cast().ok()); D3D11CreateDevice(b.as_ref(), if a.is_some() { D3D_DRIVER_TYPE_UNKNOWN } else { D3D_DRIVER_TYPE_WARP }, HMODULE::default(), flags, Some(&[D3D_FEATURE_LEVEL_11_0]), D3D11_SDK_VERSION, Some(&mut d), None, Some(&mut c))?; Ok((d.unwrap(), c.unwrap())) };
        for a in &list { let d = a.GetDesc1()?; if d.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 != 0 { continue; } if let Ok((dev, ctx)) = make(Some(a)) { let n = String::from_utf16_lossy(&d.Description); return Ok(Gfx { dev, ctx, name: n.trim_end_matches('\0').into(), vram: d.DedicatedVideoMemory as u64, sc: None, bb: None, size: (0, 0) }); } }
        let (dev, ctx) = make(None)?; Ok(Gfx { dev, ctx, name: "WARP".into(), vram: 0, sc: None, bb: None, size: (0, 0) })
    } }
    pub fn window(&mut self, hwnd: HWND, w: u32, h: u32) -> Result<()> { unsafe {
        let d: IDXGIDevice1 = self.dev.cast()?; d.SetMaximumFrameLatency(1)?; let f: IDXGIFactory2 = d.GetAdapter()?.GetParent()?;
        let sc = f.CreateSwapChainForHwnd(&self.dev, hwnd, &DXGI_SWAP_CHAIN_DESC1 { Width: w, Height: h, Format: DXGI_FORMAT_B8G8R8A8_UNORM, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT, BufferCount: 2, SwapEffect: DXGI_SWAP_EFFECT_FLIP_DISCARD, Scaling: DXGI_SCALING_NONE, ..Default::default() }, None, None)?;
        let _ = f.MakeWindowAssociation(hwnd, DXGI_MWA_NO_ALT_ENTER | DXGI_MWA_NO_WINDOW_CHANGES); self.sc = Some(sc); self.size = (w, h); self.back()
    } }
    fn back(&mut self) -> Result<()> { unsafe { let t: ID3D11Texture2D = self.sc.as_ref().unwrap().GetBuffer(0)?; let mut v = None; self.dev.CreateRenderTargetView(&t, None, Some(&mut v))?; self.bb = v; Ok(()) } }
    pub fn resize(&mut self, w: u32, h: u32) -> Result<()> { if self.size == (w, h) || self.sc.is_none() || w == 0 || h == 0 { return Ok(()); } unsafe { self.ctx.OMSetRenderTargets(None, None); self.bb = None; self.sc.as_ref().unwrap().ResizeBuffers(0, w, h, DXGI_FORMAT_UNKNOWN, DXGI_SWAP_CHAIN_FLAG(0))?; } self.size = (w, h); self.back() }
    pub fn bb(&self) -> Option<&Rtv> { self.bb.as_ref() }
    // 0: показали, 1: окно закрыто другими, 2: устройство потеряно, всё нужно создать заново
    pub fn present(&self, sync: u32) -> u8 { match &self.sc { Some(s) => unsafe { let r = s.Present(sync, DXGI_PRESENT(0)); if r == DXGI_ERROR_DEVICE_REMOVED || r == DXGI_ERROR_DEVICE_RESET { 2 } else { (r == DXGI_STATUS_OCCLUDED) as u8 } }, None => 0 } }
    // та же видеокарта для загрузки в другом потоке
    // после загрузки мира драйвер держит ненужные черновики, отдаём их системе
    pub fn trim(&self) { unsafe { self.ctx.Flush(); if let Ok(d) = self.dev.cast::<IDXGIDevice3>() { d.Trim(); } } }
    pub fn share(g: &Gfx) -> Gfx { Gfx { dev: g.dev.clone(), ctx: g.ctx.clone(), name: String::new(), vram: 0, sc: None, bb: None, size: (0, 0) } }

    pub fn tex(&self, w: u32, h: u32, fmt: DXGI_FORMAT, rt: bool, data: Option<(&[u8], u32)>) -> Result<Tex> { unsafe {
        let init = data.map(|(d, p)| D3D11_SUBRESOURCE_DATA { pSysMem: d.as_ptr() as _, SysMemPitch: p, SysMemSlicePitch: 0 }); let mut t = None;
        self.dev.CreateTexture2D(&D3D11_TEXTURE2D_DESC { Width: w, Height: h, MipLevels: 1, ArraySize: 1, Format: fmt, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, Usage: if init.is_some() && !rt { D3D11_USAGE_IMMUTABLE } else { D3D11_USAGE_DEFAULT }, BindFlags: (D3D11_BIND_SHADER_RESOURCE.0 | if rt { D3D11_BIND_RENDER_TARGET.0 } else { 0 }) as u32, ..Default::default() }, init.as_ref().map(|i| i as *const _), Some(&mut t))?;
        let t = t.unwrap(); let (mut s, mut r) = (None, None); self.dev.CreateShaderResourceView(&t, None, Some(&mut s))?; if rt { self.dev.CreateRenderTargetView(&t, None, Some(&mut r))?; } Ok(Tex { t, srv: s, rtv: r, w, h })
    } }
    // глубина, которую потом можно читать
    pub fn depth(&self, w: u32, h: u32, small: bool) -> Result<(Srv, Dsv)> { unsafe {
        let (a, b, c) = if small { (DXGI_FORMAT_R16_TYPELESS, DXGI_FORMAT_R16_UNORM, DXGI_FORMAT_D16_UNORM) } else { (DXGI_FORMAT_R32_TYPELESS, DXGI_FORMAT_R32_FLOAT, DXGI_FORMAT_D32_FLOAT) }; let (mut t, mut s, mut d) = (None, None, None);
        self.dev.CreateTexture2D(&D3D11_TEXTURE2D_DESC { Width: w, Height: h, MipLevels: 1, ArraySize: 1, Format: a, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, Usage: D3D11_USAGE_DEFAULT, BindFlags: (D3D11_BIND_SHADER_RESOURCE.0 | D3D11_BIND_DEPTH_STENCIL.0) as u32, ..Default::default() }, None, Some(&mut t))?; let t = t.unwrap();
        self.dev.CreateShaderResourceView(&t, Some(&D3D11_SHADER_RESOURCE_VIEW_DESC { Format: b, ViewDimension: D3D11_SRV_DIMENSION_TEXTURE2D, Anonymous: D3D11_SHADER_RESOURCE_VIEW_DESC_0 { Texture2D: D3D11_TEX2D_SRV { MostDetailedMip: 0, MipLevels: 1 } } }), Some(&mut s))?;
        self.dev.CreateDepthStencilView(&t, Some(&D3D11_DEPTH_STENCIL_VIEW_DESC { Format: c, ViewDimension: D3D11_DSV_DIMENSION_TEXTURE2D, ..Default::default() }), Some(&mut d))?; Ok((s.unwrap(), d.unwrap()))
    } }
    pub fn buf(&self, size: usize, usage: D3D11_USAGE, bind: u32, misc: u32, stride: u32, data: Option<&[u8]>) -> Result<ID3D11Buffer> { unsafe {
        let init = data.map(|d| D3D11_SUBRESOURCE_DATA { pSysMem: d.as_ptr() as _, ..Default::default() }); let mut b = None;
        self.dev.CreateBuffer(&D3D11_BUFFER_DESC { ByteWidth: size as u32, Usage: usage, BindFlags: bind, CPUAccessFlags: if usage == D3D11_USAGE_DYNAMIC { D3D11_CPU_ACCESS_WRITE.0 as u32 } else if usage == D3D11_USAGE_STAGING { D3D11_CPU_ACCESS_READ.0 as u32 } else { 0 }, MiscFlags: misc, StructureByteStride: stride }, init.as_ref().map(|i| i as *const _), Some(&mut b))?; Ok(b.unwrap())
    } }
    pub fn cb<T>(&self) -> Result<ID3D11Buffer> { self.buf((size_of::<T>() + 15) & !15, D3D11_USAGE_DEFAULT, D3D11_BIND_CONSTANT_BUFFER.0 as u32, 0, 0, None) }
    pub fn set<T>(&self, b: &ID3D11Buffer, v: &T) { unsafe { self.ctx.UpdateSubresource(b, 0, None, v as *const T as _, 0, 0) } }
    // массив по 16 байт только для чтения
    pub fn quads(&self, d: &[[u32; 4]]) -> Result<(ID3D11Buffer, Srv)> { unsafe { let b = self.buf(d.len() * 16, D3D11_USAGE_IMMUTABLE, D3D11_BIND_SHADER_RESOURCE.0 as u32, D3D11_RESOURCE_MISC_BUFFER_STRUCTURED.0 as u32, 16, Some(bytes(d)))?; let mut s = None; self.dev.CreateShaderResourceView(&b, None, Some(&mut s))?; Ok((b, s.unwrap())) } }
    // байтовый буфер, в который пишет видеокарта
    pub fn raw(&self, size: usize, bind: D3D11_BIND_FLAG, misc: u32) -> Result<(ID3D11Buffer, ID3D11UnorderedAccessView)> { unsafe {
        let b = self.buf(size, D3D11_USAGE_DEFAULT, (bind.0 | D3D11_BIND_UNORDERED_ACCESS.0) as u32, misc | D3D11_RESOURCE_MISC_BUFFER_ALLOW_RAW_VIEWS.0 as u32, 0, None)?; let mut u = None;
        self.dev.CreateUnorderedAccessView(&b, Some(&D3D11_UNORDERED_ACCESS_VIEW_DESC { Format: DXGI_FORMAT_R32_TYPELESS, ViewDimension: D3D11_UAV_DIMENSION_BUFFER, Anonymous: D3D11_UNORDERED_ACCESS_VIEW_DESC_0 { Buffer: D3D11_BUFFER_UAV { FirstElement: 0, NumElements: size as u32 / 4, Flags: D3D11_BUFFER_UAV_FLAG_RAW.0 as u32 } } }), Some(&mut u))?; Ok((b, u.unwrap()))
    } }
    pub fn vs(&self, c: &[u8]) -> Result<ID3D11VertexShader> { let mut s = None; unsafe { self.dev.CreateVertexShader(c, None, Some(&mut s))?; } Ok(s.unwrap()) }
    pub fn ps(&self, c: &[u8]) -> Result<ID3D11PixelShader> { let mut s = None; unsafe { self.dev.CreatePixelShader(c, None, Some(&mut s))?; } Ok(s.unwrap()) }
    pub fn cs(&self, c: &[u8]) -> Result<ID3D11ComputeShader> { let mut s = None; unsafe { self.dev.CreateComputeShader(c, None, Some(&mut s))?; } Ok(s.unwrap()) }
    pub fn sampler(&self, k: Pick) -> Result<Sam> { let (wrap, cl) = (D3D11_TEXTURE_ADDRESS_WRAP, D3D11_TEXTURE_ADDRESS_CLAMP); let (f, a) = match k { Pick::Blocks => (D3D11_FILTER_MIN_LINEAR_MAG_POINT_MIP_LINEAR, wrap), Pick::Shade => (D3D11_FILTER_COMPARISON_MIN_MAG_LINEAR_MIP_POINT, cl), Pick::Smooth => (D3D11_FILTER_MIN_MAG_MIP_LINEAR, cl), Pick::Repeat => (D3D11_FILTER_MIN_MAG_MIP_POINT, wrap), Pick::Sharp => (D3D11_FILTER_MIN_MAG_MIP_POINT, cl) }; let mut s = None; unsafe { self.dev.CreateSamplerState(&D3D11_SAMPLER_DESC { Filter: f, AddressU: a, AddressV: a, AddressW: a, MaxAnisotropy: 1, ComparisonFunc: if k == Pick::Shade { D3D11_COMPARISON_LESS_EQUAL } else { D3D11_COMPARISON_NEVER }, MaxLOD: f32::MAX, ..Default::default() }, Some(&mut s))?; } Ok(s.unwrap()) }
    pub fn index(&self, ix: &[u16]) -> Result<Buf> { self.buf(ix.len() * 2, D3D11_USAGE_IMMUTABLE, D3D11_BIND_INDEX_BUFFER.0 as u32, 0, 0, Some(bytes(ix))) }
    pub fn stream(&self, n: usize) -> Result<Buf> { self.buf(n, D3D11_USAGE_DYNAMIC, D3D11_BIND_VERTEX_BUFFER.0 as u32, 0, 0, None) }
    fn layout(&self, e: &[(PCSTR, DXGI_FORMAT, u32)], c: &[u8]) -> Result<Il> { let e: Vec<_> = e.iter().map(|&(n, f, o)| D3D11_INPUT_ELEMENT_DESC { SemanticName: n, SemanticIndex: 0, Format: f, InputSlot: 0, AlignedByteOffset: o, InputSlotClass: D3D11_INPUT_PER_INSTANCE_DATA, InstanceDataStepRate: 1 }).collect(); let mut l = None; unsafe { self.dev.CreateInputLayout(&e, c, Some(&mut l))?; } Ok(l.unwrap()) }
    pub fn il_base(&self) -> Result<Il> { self.layout(&[(s!("BASE"), DXGI_FORMAT_R32_UINT, 0)], cso!("vs_geo")) } pub fn il_cube(&self) -> Result<Il> { self.layout(&[(s!("A"), RGBA32F, 0), (s!("B"), RGBA32F, 16), (s!("D"), RGBA32F, 32)], cso!("vs_cube")) }
    // cull: 0 рисуем обе стороны, 1 прячем изнанку, 2 прячем лицо
    pub fn raster(&self, cull: u8, bias: i32, sl: f32) -> Result<Rs> { let mut r = None; unsafe { self.dev.CreateRasterizerState(&D3D11_RASTERIZER_DESC { FillMode: D3D11_FILL_SOLID, CullMode: [D3D11_CULL_NONE, D3D11_CULL_BACK, D3D11_CULL_FRONT][cull as usize], FrontCounterClockwise: true.into(), DepthBias: bias, SlopeScaledDepthBias: sl, DepthClipEnable: true.into(), ..Default::default() }, Some(&mut r))?; } Ok(r.unwrap()) }
    pub fn deep(&self, on: bool) -> Result<Ds> { let mut r = None; unsafe { self.dev.CreateDepthStencilState(&D3D11_DEPTH_STENCIL_DESC { DepthEnable: on.into(), DepthWriteMask: D3D11_DEPTH_WRITE_MASK_ALL, DepthFunc: D3D11_COMPARISON_LESS_EQUAL, ..Default::default() }, Some(&mut r))?; } Ok(r.unwrap()) }
    // картинки блоков 16 на 16 стопкой, у каждой пять размеров
    pub fn blocks(&self, layers: u32, mips: &[Vec<u8>]) -> Result<Srv> { let init: Vec<_> = mips.iter().map(|b| D3D11_SUBRESOURCE_DATA { pSysMem: b.as_ptr() as _, SysMemPitch: ((b.len() / 4) as f32).sqrt() as u32 * 4, SysMemSlicePitch: 0 }).collect(); let (mut t, mut s) = (None, None); unsafe { self.dev.CreateTexture2D(&D3D11_TEXTURE2D_DESC { Width: 16, Height: 16, MipLevels: 5, ArraySize: layers, Format: DXGI_FORMAT_R8G8B8A8_UNORM_SRGB, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, Usage: D3D11_USAGE_IMMUTABLE, BindFlags: D3D11_BIND_SHADER_RESOURCE.0 as u32, ..Default::default() }, Some(init.as_ptr()), Some(&mut t))?; self.dev.CreateShaderResourceView(&t.unwrap(), None, Some(&mut s))?; } Ok(s.unwrap()) }
    // ---------- рисование ----------
    pub fn fill(&self, t: &Tex, px: &[u32]) { unsafe { self.ctx.UpdateSubresource(&t.t, 0, None, px.as_ptr() as _, t.w * 4, 0); } }
    // только изменившийся кусок: r = слева, сверху, справа, снизу
    pub fn patch(&self, t: &Tex, px: &[u32], r: [i32; 4]) { let b = D3D11_BOX { left: r[0] as u32, top: r[1] as u32, front: 0, right: r[2] as u32, bottom: r[3] as u32, back: 1 }; unsafe { self.ctx.UpdateSubresource(&t.t, 0, Some(&b), px[(r[1] as u32 * t.w + r[0] as u32) as usize..].as_ptr() as _, t.w * 4, 0); } }
    // дописать в буфер, который видеокарта сейчас читает. fresh: начать его заново
    pub fn write(&self, b: &Buf, at: usize, d: &[u8], fresh: bool) -> bool { unsafe { let mut m = D3D11_MAPPED_SUBRESOURCE::default(); if self.ctx.Map(b, 0, if fresh { D3D11_MAP_WRITE_DISCARD } else { D3D11_MAP_WRITE_NO_OVERWRITE }, 0, Some(&mut m)).is_err() { return false; } std::ptr::copy_nonoverlapping(d.as_ptr(), (m.pData as *mut u8).add(at), d.len()); self.ctx.Unmap(b, 0); true } }
    pub fn begin(&self, cb: &[Buf; 3], sam: &[Option<Sam>; 5]) { unsafe { let c = &self.ctx; let b = cb.clone().map(Some); c.VSSetConstantBuffers(0, Some(&b)); c.PSSetConstantBuffers(0, Some(&b)); c.PSSetSamplers(0, Some(sam)); c.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST); c.OMSetBlendState(None, None, !0); } }
    pub fn view(&self, w: u32, h: u32) { unsafe { self.ctx.RSSetViewports(Some(&[D3D11_VIEWPORT { Width: w as f32, Height: h as f32, MaxDepth: 1.0, ..Default::default() }])) } }
    pub fn shaders(&self, v: &Vs, p: Option<&Ps>) { unsafe { self.ctx.VSSetShader(v, None); self.ctx.PSSetShader(p, None); } }
    pub fn srv(&self, slot: u32, s: &[Option<Srv>]) { unsafe { self.ctx.PSSetShaderResources(slot, Some(s)); } } pub fn srv_all(&self, s: &[Option<Srv>]) { unsafe { self.ctx.VSSetShaderResources(0, Some(s)); } self.srv(0, s); }
    pub fn out(&self, r: &[Option<Rtv>], d: Option<&Dsv>) { unsafe { self.ctx.OMSetRenderTargets(if r.is_empty() { None } else { Some(r) }, d); } }
    pub fn wipe(&self, r: &Rtv) { unsafe { self.ctx.ClearRenderTargetView(r, &[0.0; 4]); } } pub fn wipe_depth(&self, d: &Dsv) { unsafe { self.ctx.ClearDepthStencilView(d, D3D11_CLEAR_DEPTH.0 as u32, 1.0, 0); } }
    pub fn set_raster(&self, r: &Rs) { unsafe { self.ctx.RSSetState(r); } } pub fn set_deep(&self, d: &Ds) { unsafe { self.ctx.OMSetDepthStencilState(d, 0); } }
    pub fn feed(&self, il: &Il, idx: Option<&Buf>, b: &Buf, stride: u32) { unsafe { self.ctx.IASetInputLayout(il); if let Some(i) = idx { self.ctx.IASetIndexBuffer(i, DXGI_FORMAT_R16_UINT, 0); } self.ctx.IASetVertexBuffers(0, 1, Some(&Some(b.clone())), Some(&stride), Some(&0)); } }
    // n граней, начиная с номера, который лежит в буфере на месте at
    pub fn quads_at(&self, at: u32, _first: u32, n: u32) { unsafe { self.ctx.DrawIndexedInstanced(n * 6, 1, 0, 0, at); } }
    pub fn cubes(&self, n: u32) { unsafe { self.ctx.DrawInstanced(36, n, 0, 0); } } pub fn faces(&self, n: u32) { unsafe { self.ctx.DrawInstanced(6, n, 0, 0); } } pub fn tri(&self) { unsafe { self.ctx.IASetInputLayout(None); self.ctx.Draw(3, 0); } }
    pub fn end(&self) { unsafe { self.ctx.ClearState(); self.ctx.Flush(); } }
    // последний шаг: мир и интерфейс в окно
    pub fn screen(&self, w: u32, h: u32, rs: &Rs, vs: &Vs, ps: &Ps, cb: &Buf, sam: &[Option<Sam>; 5], s: &[Option<Srv>; 4]) { unsafe { let c = &self.ctx; c.OMSetRenderTargets(Some(&[self.bb().cloned()]), None); self.view(w, h); c.RSSetState(rs); c.OMSetBlendState(None, None, !0); c.OMSetDepthStencilState(None, 0); c.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST); self.shaders(vs, Some(ps)); c.PSSetConstantBuffers(3, Some(&[Some(cb.clone())])); c.PSSetSamplers(0, Some(sam)); self.srv(10, s); self.tri(); self.srv(10, &[None, None, None, None]); c.OMSetRenderTargets(None, None); } }
    // ---------- список видимого: видеокарта сама отмечает номера и собирает из них индексы ----------
    pub fn seen(&self, words: usize, cap: usize) -> Result<Seen> { let mask = self.raw(words * 4, D3D11_BIND_FLAG(0), 0)?.1; unsafe { self.ctx.ClearUnorderedAccessViewUint(&mask, &[0; 4]); } Ok(Seen { mask, idx: self.raw(cap * 24, D3D11_BIND_INDEX_BUFFER, 0)?, args: self.raw(20, D3D11_BIND_FLAG(0), D3D11_RESOURCE_MISC_DRAWINDIRECT_ARGS.0 as u32)?, ok: false }) }
    fn uavs(&self, l: Option<&Seen>) { let u = match l { Some(l) => [Some(l.mask.clone()), Some(l.idx.1.clone()), Some(l.args.1.clone())], None => [None, None, None] }; unsafe { self.ctx.CSSetUnorderedAccessViews(0, 3, Some(u.as_ptr()), None); } }
    pub fn mark(&self, l: &mut Seen, t: &Tex, s: &Cs, cb: &Buf, _far: u32) { unsafe { let x = &self.ctx; x.CSSetConstantBuffers(0, Some(&[Some(cb.clone())])); self.uavs(Some(l)); x.CSSetShaderResources(5, Some(&[t.srv.clone()])); x.CSSetShader(s, None); x.Dispatch(t.w.div_ceil(8), t.h.div_ceil(8), 1); self.uavs(None); x.CSSetShaderResources(5, Some(&[None])); } }
    pub fn pack(&self, l: &mut Seen, words: u32, _far: u32, s: &Cs) { unsafe { let x = &self.ctx; x.UpdateSubresource(&l.args.0, 0, None, [0u32, 1, 0, 0, 0].as_ptr() as _, 0, 0); self.uavs(Some(l)); x.CSSetShader(s, None); x.Dispatch(words.div_ceil(64), 1, 1); self.uavs(None); } }
    pub fn draw_seen(&self, l: &Seen) { unsafe { self.ctx.IASetInputLayout(None); self.ctx.IASetIndexBuffer(&l.idx.0, DXGI_FORMAT_R32_UINT, 0); self.ctx.DrawIndexedInstancedIndirect(&l.args.0, 0); } }
    pub fn seen_n(&self, l: &Seen) -> u32 { self.cell(&l.args.0, 0, 5).map_or(0, |v| v[0] / 6) }
    // ---------- спросить у видеокарты ----------
    // первое слово точки x, y. Заодно ждёт, пока видеокарта дорисует
    pub fn word(&self, t: &Tex, x: u32, y: u32) -> Option<u32> { unsafe { let mut q = D3D11_TEXTURE2D_DESC::default(); t.t.GetDesc(&mut q); let mut s = None; self.dev.CreateTexture2D(&D3D11_TEXTURE2D_DESC { Width: 1, Height: 1, MipLevels: 1, ArraySize: 1, Format: q.Format, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, Usage: D3D11_USAGE_STAGING, CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32, ..Default::default() }, None, Some(&mut s)).ok()?; let s = s?; self.ctx.CopySubresourceRegion(&s, 0, 0, 0, 0, &t.t, 0, Some(&D3D11_BOX { left: x, top: y, front: 0, right: x + 1, bottom: y + 1, back: 1 })); let mut m = D3D11_MAPPED_SUBRESOURCE::default(); self.ctx.Map(&s, 0, D3D11_MAP_READ, 0, Some(&mut m)).ok()?; let v = *(m.pData as *const u32); self.ctx.Unmap(&s, 0); Some(v) } }
    // n слов буфера с байта i
    pub fn cell(&self, b: &Buf, i: u32, n: u32) -> Option<Vec<u32>> { unsafe { let s = self.buf(n as usize * 4, D3D11_USAGE_STAGING, 0, 0, 0, None).ok()?; self.ctx.CopySubresourceRegion(&s, 0, 0, 0, 0, b, 0, Some(&D3D11_BOX { left: i, top: 0, front: 0, right: i + n * 4, bottom: 1, back: 1 })); let mut m = D3D11_MAPPED_SUBRESOURCE::default(); self.ctx.Map(&s, 0, D3D11_MAP_READ, 0, Some(&mut m)).ok()?; let v = std::slice::from_raw_parts(m.pData as *const u32, n as usize).to_vec(); self.ctx.Unmap(&s, 0); Some(v) } }
    // цветная текстура процессору: снимки для проверок
    pub fn read(&self, t: &ID3D11Texture2D) -> Result<(u32, u32, Vec<u8>)> { unsafe {
        let mut d = D3D11_TEXTURE2D_DESC::default(); t.GetDesc(&mut d); d.Usage = D3D11_USAGE_STAGING; d.BindFlags = 0; d.MiscFlags = 0; d.CPUAccessFlags = D3D11_CPU_ACCESS_READ.0 as u32; let mut s = None; self.dev.CreateTexture2D(&d, None, Some(&mut s))?; let s = s.unwrap(); self.ctx.CopyResource(&s, t);
        let mut m = D3D11_MAPPED_SUBRESOURCE::default(); self.ctx.Map(&s, 0, D3D11_MAP_READ, 0, Some(&mut m))?; let mut o = Vec::with_capacity((d.Width * d.Height * 4) as usize); for y in 0..d.Height as usize { o.extend_from_slice(std::slice::from_raw_parts((m.pData as *const u8).add(y * m.RowPitch as usize), d.Width as usize * 4)); } self.ctx.Unmap(&s, 0); Ok((d.Width, d.Height, o))
    } }
    pub fn shot(&self) -> Option<(u32, u32, Vec<u8>)> { unsafe { let r = self.bb.as_ref()?.GetResource().ok()?; self.read(&r.cast().ok()?).ok() } }
}
pub fn bytes<T>(d: &[T]) -> &[u8] { unsafe { std::slice::from_raw_parts(d.as_ptr() as _, size_of_val(d)) } }
