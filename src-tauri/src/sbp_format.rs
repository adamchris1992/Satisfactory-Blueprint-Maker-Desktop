use flate2::read::ZlibDecoder;
use flate2::write::ZlibEncoder;
use flate2::Compression;
use std::io::{Read, Write};

pub const CHUNK_MAGIC: u32 = 0x9E2A_83C1;
pub const ARCHIVE_TAG: u32 = 0x2222_2222;
pub const MAX_CHUNK_SIZE: usize = 131_072;
pub const COMPRESSOR_ZLIB: u8 = 3;

pub struct BinaryReader<'a> {
    pub data: &'a [u8],
    pub pos: usize,
}

impl<'a> BinaryReader<'a> {
    pub fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }

    pub fn remaining(&self) -> usize {
        self.data.len().saturating_sub(self.pos)
    }

    pub fn read_bytes(&mut self, n: usize) -> Result<&'a [u8], String> {
        if self.pos + n > self.data.len() {
            return Err(format!(
                "EOF: requested {} bytes at {}, only {} left",
                n,
                self.pos,
                self.remaining()
            ));
        }
        let out = &self.data[self.pos..self.pos + n];
        self.pos += n;
        Ok(out)
    }

    pub fn u8(&mut self) -> Result<u8, String> {
        Ok(self.read_bytes(1)?[0])
    }

    pub fn i32(&mut self) -> Result<i32, String> {
        let b = self.read_bytes(4)?;
        Ok(i32::from_le_bytes(b.try_into().unwrap()))
    }

    pub fn u32(&mut self) -> Result<u32, String> {
        let b = self.read_bytes(4)?;
        Ok(u32::from_le_bytes(b.try_into().unwrap()))
    }

    pub fn u64(&mut self) -> Result<u64, String> {
        let b = self.read_bytes(8)?;
        Ok(u64::from_le_bytes(b.try_into().unwrap()))
    }

    pub fn f32(&mut self) -> Result<f32, String> {
        let b = self.read_bytes(4)?;
        Ok(f32::from_le_bytes(b.try_into().unwrap()))
    }

    pub fn f64(&mut self) -> Result<f64, String> {
        let b = self.read_bytes(8)?;
        Ok(f64::from_le_bytes(b.try_into().unwrap()))
    }

    pub fn fstr(&mut self) -> Result<String, String> {
        let length = self.i32()?;
        if length == 0 {
            return Ok(String::new());
        }
        if length > 0 {
            let n = length as usize;
            let raw = self.read_bytes(n)?;
            let slice = if n > 0 { &raw[..n - 1] } else { raw };
            return Ok(String::from_utf8_lossy(slice).into_owned());
        }
        let char_count = (-length) as usize;
        let raw = self.read_bytes(char_count * 2)?;
        let u16s: Vec<u16> = raw[..raw.len().saturating_sub(2)]
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        Ok(String::from_utf16_lossy(&u16s))
    }

    pub fn fobj_ref(&mut self) -> Result<(String, String), String> {
        Ok((self.fstr()?, self.fstr()?))
    }
}

pub struct BinaryWriter {
    buf: Vec<u8>,
}

impl BinaryWriter {
    pub fn new() -> Self {
        Self { buf: Vec::new() }
    }

    pub fn write_bytes(&mut self, b: &[u8]) {
        self.buf.extend_from_slice(b);
    }

    pub fn u8(&mut self, v: u8) {
        self.buf.push(v);
    }

    pub fn i32(&mut self, v: i32) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }

    pub fn u32(&mut self, v: u32) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }

    pub fn u64(&mut self, v: u64) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }

    pub fn f32(&mut self, v: f32) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }

    pub fn f64(&mut self, v: f64) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }

    pub fn fstr(&mut self, s: &str) {
        if s.is_empty() {
            self.i32(0);
            return;
        }
        if s.is_ascii() {
            self.i32((s.len() + 1) as i32);
            self.buf.extend_from_slice(s.as_bytes());
            self.buf.push(0);
        } else {
            let u16s: Vec<u16> = s.encode_utf16().collect();
            self.i32(-((u16s.len() + 1) as i32));
            for u in u16s {
                self.buf.extend_from_slice(&u.to_le_bytes());
            }
            self.buf.extend_from_slice(&[0, 0]);
        }
    }

    pub fn fobj_ref(&mut self, r: &(String, String)) {
        self.fstr(&r.0);
        self.fstr(&r.1);
    }

    pub fn into_bytes(self) -> Vec<u8> {
        self.buf
    }
}

#[derive(Clone, Debug)]
pub struct BlueprintConfig {
    pub version: u32,
    pub description: String,
    pub icon_id: i32,
    pub color: [f32; 4],
    pub icon_library_path: String,
    pub icon_library_name: String,
    pub tail: Vec<u8>,
}

impl Default for BlueprintConfig {
    fn default() -> Self {
        Self {
            version: 6,
            description: String::new(),
            icon_id: 4,
            color: [0.107023, 0.434154, 0.558340, 1.0],
            icon_library_path: "/Game/FactoryGame/-Shared/Blueprint/IconLibrary".to_string(),
            icon_library_name: "IconLibrary".to_string(),
            tail: vec![0x06, 0x00, 0x00, 0x00, 0x00],
        }
    }
}

impl BlueprintConfig {
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut w = BinaryWriter::new();
        w.u32(self.version);
        w.fstr(&self.description);
        w.i32(self.icon_id);
        for c in self.color {
            w.f32(c);
        }
        w.fstr(&self.icon_library_path);
        w.fstr(&self.icon_library_name);
        w.write_bytes(&self.tail);
        w.into_bytes()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct PropertyTypeNode {
    pub name: String,
    pub inner: Vec<PropertyTypeNode>,
}

impl PropertyTypeNode {
    pub fn new(name: &str, inner: Vec<PropertyTypeNode>) -> Self {
        Self {
            name: name.to_string(),
            inner,
        }
    }

    pub fn read(r: &mut BinaryReader) -> Result<Self, String> {
        let name = r.fstr()?;
        let inner_count = r.u32()? as usize;
        let mut inner = Vec::with_capacity(inner_count);
        for _ in 0..inner_count {
            inner.push(Self::read(r)?);
        }
        Ok(Self { name, inner })
    }

    pub fn write(&self, w: &mut BinaryWriter) {
        w.fstr(&self.name);
        w.u32(self.inner.len() as u32);
        for child in &self.inner {
            child.write(w);
        }
    }
}

#[derive(Clone, Debug)]
pub struct PropertyTag {
    pub name: String,
    pub prop_type: PropertyTypeNode,
    pub size: u32,
    pub flags: u8,
    pub raw_value: Vec<u8>,
}

impl PropertyTag {
    pub fn read_list(r: &mut BinaryReader) -> Result<(u8, Vec<PropertyTag>), String> {
        let leading_byte = r.u8()?;
        let mut tags = Vec::new();
        loop {
            let name = r.fstr()?;
            if name == "None" {
                break;
            }
            let prop_type = PropertyTypeNode::read(r)?;
            let size = r.u32()?;
            let flags = r.u8()?;
            let raw_value = r.read_bytes(size as usize)?.to_vec();
            tags.push(Self {
                name,
                prop_type,
                size,
                flags,
                raw_value,
            });
        }
        Ok((leading_byte, tags))
    }

    pub fn write_list(w: &mut BinaryWriter, leading_byte: u8, tags: &[PropertyTag]) {
        w.u8(leading_byte);
        for tag in tags {
            w.fstr(&tag.name);
            tag.prop_type.write(w);
            w.u32(tag.raw_value.len() as u32);
            w.u8(tag.flags);
            w.write_bytes(&tag.raw_value);
        }
        w.fstr("None");
    }
}

#[derive(Clone, Debug)]
pub struct BlueprintObjectHeader {
    pub obj_type: u32, // 1 = Actor, 0 = Component
    pub type_path: String,
    pub root_object: String,
    pub instance_name: String,
    pub flags: u32,
    pub need_transform: u32,
    pub rotation: [f32; 4],
    pub translation: [f32; 3],
    pub scale: [f32; 3],
    pub was_placed_in_level: u32,
    pub outer_path_name: String,
}

impl BlueprintObjectHeader {
    pub fn read(r: &mut BinaryReader) -> Result<Self, String> {
        let obj_type = r.u32()?;
        let type_path = r.fstr()?;
        let root_object = r.fstr()?;
        let instance_name = r.fstr()?;
        let flags = r.u32()?;
        if obj_type == 1 {
            let need_transform = r.u32()?;
            let rotation = [r.f32()?, r.f32()?, r.f32()?, r.f32()?];
            let translation = [r.f32()?, r.f32()?, r.f32()?];
            let scale = [r.f32()?, r.f32()?, r.f32()?];
            let was_placed_in_level = r.u32()?;
            Ok(Self {
                obj_type,
                type_path,
                root_object,
                instance_name,
                flags,
                need_transform,
                rotation,
                translation,
                scale,
                was_placed_in_level,
                outer_path_name: String::new(),
            })
        } else if obj_type == 0 {
            let outer_path_name = r.fstr()?;
            Ok(Self {
                obj_type,
                type_path,
                root_object,
                instance_name,
                flags,
                need_transform: 0,
                rotation: [0.0, 0.0, 0.0, 1.0],
                translation: [0.0, 0.0, 0.0],
                scale: [1.0, 1.0, 1.0],
                was_placed_in_level: 0,
                outer_path_name,
            })
        } else {
            Err(format!("Unsupported object type {}", obj_type))
        }
    }

    pub fn write(&self, w: &mut BinaryWriter) {
        w.u32(self.obj_type);
        w.fstr(&self.type_path);
        w.fstr(&self.root_object);
        w.fstr(&self.instance_name);
        w.u32(self.flags);
        if self.obj_type == 1 {
            w.u32(self.need_transform);
            for v in self.rotation {
                w.f32(v);
            }
            for v in self.translation {
                w.f32(v);
            }
            for v in self.scale {
                w.f32(v);
            }
            w.u32(self.was_placed_in_level);
        } else {
            w.fstr(&self.outer_path_name);
        }
    }
}

#[derive(Clone, Debug)]
pub struct BlueprintObjectBody {
    pub obj_type: u32,
    pub parent_ref: Option<(String, String)>,
    pub component_refs: Vec<(String, String)>,
    pub leading_byte: u8,
    pub properties: Vec<PropertyTag>,
    pub trailing_bytes: Vec<u8>,
    pub raw_fallback: Option<Vec<u8>>,
}

impl BlueprintObjectBody {
    pub fn read(data: &[u8], obj_type: u32) -> Result<Self, String> {
        let mut r = BinaryReader::new(data);
        let mut parent_ref = None;
        let mut component_refs = Vec::new();
        if obj_type == 1 {
            parent_ref = Some(r.fobj_ref()?);
            let comp_count = r.u32()? as usize;
            for _ in 0..comp_count {
                component_refs.push(r.fobj_ref()?);
            }
        }
        let saved_pos = r.pos;
        let mut r2 = BinaryReader::new(&data[saved_pos..]);
        if let Ok((leading_byte, properties)) = PropertyTag::read_list(&mut r2) {
            let trailing_bytes = r2.read_bytes(r2.remaining())?.to_vec();
            Ok(Self {
                obj_type,
                parent_ref,
                component_refs,
                leading_byte,
                properties,
                trailing_bytes,
                raw_fallback: None,
            })
        } else {
            Ok(Self {
                obj_type,
                parent_ref,
                component_refs,
                leading_byte: 0,
                properties: Vec::new(),
                trailing_bytes: Vec::new(),
                raw_fallback: Some(data[saved_pos..].to_vec()),
            })
        }
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        let mut w = BinaryWriter::new();
        if self.obj_type == 1 {
            if let Some(ref pref) = self.parent_ref {
                w.fobj_ref(pref);
            } else {
                w.fobj_ref(&(String::new(), String::new()));
            }
            w.u32(self.component_refs.len() as u32);
            for cref in &self.component_refs {
                w.fobj_ref(cref);
            }
        }
        if let Some(ref fb) = self.raw_fallback {
            w.write_bytes(fb);
        } else {
            PropertyTag::write_list(&mut w, self.leading_byte, &self.properties);
            w.write_bytes(&self.trailing_bytes);
        }
        w.into_bytes()
    }

    pub fn get_prop(&self, name: &str) -> Option<&PropertyTag> {
        self.properties.iter().find(|p| p.name == name)
    }

    pub fn get_prop_mut(&mut self, name: &str) -> Option<&mut PropertyTag> {
        self.properties.iter_mut().find(|p| p.name == name)
    }
}

#[derive(Clone, Debug)]
pub struct BlueprintFile {
    pub header_version: u32,
    pub save_version: u32,
    pub build_version: u32,
    pub dimensions: [u32; 3],
    pub item_costs: Vec<(String, String, u32)>,
    pub recipes: Vec<(String, String)>,
    pub extra_header_bytes: Vec<u8>,
    pub headers: Vec<BlueprintObjectHeader>,
    pub bodies: Vec<BlueprintObjectBody>,
}

impl BlueprintFile {
    pub fn from_bytes(data: &[u8]) -> Result<Self, String> {
        let mut r = BinaryReader::new(data);
        let header_version = r.u32()?;
        let save_version = r.u32()?;
        let build_version = r.u32()?;
        let dimensions = [r.u32()?, r.u32()?, r.u32()?];

        let cost_count = r.u32()? as usize;
        let mut item_costs = Vec::with_capacity(cost_count);
        for _ in 0..cost_count {
            item_costs.push((r.fstr()?, r.fstr()?, r.u32()?));
        }

        let recipe_count = r.u32()? as usize;
        let mut recipes = Vec::with_capacity(recipe_count);
        for _ in 0..recipe_count {
            recipes.push((r.fstr()?, r.fstr()?));
        }

        let magic = CHUNK_MAGIC.to_le_bytes();
        let chunk_start = data[r.pos..]
            .windows(4)
            .position(|w| w == magic)
            .map(|rel| r.pos + rel)
            .ok_or_else(|| "Could not find UE compressed chunk magic 0x9E2A83C1".to_string())?;

        let extra_header_bytes = r.read_bytes(chunk_start - r.pos)?.to_vec();

        let mut raw = Vec::new();
        while r.remaining() > 0 {
            let sig = r.u32()?;
            let tag = r.u32()?;
            if sig != CHUNK_MAGIC || tag != ARCHIVE_TAG {
                return Err(format!("Invalid chunk header: sig={:#x} tag={:#x}", sig, tag));
            }
            let _max_chunk = r.u64()?;
            let compressor = r.u8()?;
            if compressor != COMPRESSOR_ZLIB {
                return Err(format!("Unsupported compressor id {}", compressor));
            }
            let comp_size = r.u64()? as usize;
            let _uncomp_size = r.u64()?;
            let _comp_size2 = r.u64()?;
            let _uncomp_size2 = r.u64()?;
            let comp_data = r.read_bytes(comp_size)?;
            let mut dec = ZlibDecoder::new(comp_data);
            dec.read_to_end(&mut raw)
                .map_err(|e| format!("Zlib decompress error: {}", e))?;
        }

        let mut rr = BinaryReader::new(&raw);
        let _total_rem = rr.u32()?;
        let _hdr_bytes = rr.u32()?;
        let obj_count = rr.u32()? as usize;
        let mut headers = Vec::with_capacity(obj_count);
        for _ in 0..obj_count {
            headers.push(BlueprintObjectHeader::read(&mut rr)?);
        }

        let _body_bytes = rr.u32()?;
        let body_count = rr.u32()? as usize;
        if body_count != obj_count {
            return Err(format!("Body count {} != header count {}", body_count, obj_count));
        }
        let mut bodies = Vec::with_capacity(body_count);
        for i in 0..body_count {
            let bsize = rr.u32()? as usize;
            let bdata = rr.read_bytes(bsize)?;
            bodies.push(BlueprintObjectBody::read(bdata, headers[i].obj_type)?);
        }

        Ok(Self {
            header_version,
            save_version,
            build_version,
            dimensions,
            item_costs,
            recipes,
            extra_header_bytes,
            headers,
            bodies,
        })
    }

    pub fn to_raw_body(&self) -> Vec<u8> {
        let mut hdr_w = BinaryWriter::new();
        hdr_w.u32(self.headers.len() as u32);
        for h in &self.headers {
            h.write(&mut hdr_w);
        }
        let hdr_payload = hdr_w.into_bytes();

        let mut body_w = BinaryWriter::new();
        body_w.u32(self.bodies.len() as u32);
        for b in &self.bodies {
            let bdata = b.to_bytes();
            body_w.u32(bdata.len() as u32);
            body_w.write_bytes(&bdata);
        }
        let body_payload = body_w.into_bytes();

        let mut inner_w = BinaryWriter::new();
        inner_w.u32(hdr_payload.len() as u32);
        inner_w.write_bytes(&hdr_payload);
        inner_w.u32(body_payload.len() as u32);
        inner_w.write_bytes(&body_payload);
        let inner = inner_w.into_bytes();

        let mut out_w = BinaryWriter::new();
        out_w.u32(inner.len() as u32);
        out_w.write_bytes(&inner);
        out_w.into_bytes()
    }

    pub fn to_bytes(&self) -> Result<Vec<u8>, String> {
        let mut w = BinaryWriter::new();
        w.u32(self.header_version);
        w.u32(self.save_version);
        w.u32(self.build_version);
        for d in self.dimensions {
            w.u32(d);
        }

        w.u32(self.item_costs.len() as u32);
        for (lvl, path, amt) in &self.item_costs {
            w.fstr(lvl);
            w.fstr(path);
            w.u32(*amt);
        }

        w.u32(self.recipes.len() as u32);
        for (lvl, path) in &self.recipes {
            w.fstr(lvl);
            w.fstr(path);
        }

        w.write_bytes(&self.extra_header_bytes);

        let raw = self.to_raw_body();
        for chunk in raw.chunks(MAX_CHUNK_SIZE) {
            let mut enc = ZlibEncoder::new(Vec::new(), Compression::default());
            enc.write_all(chunk)
                .map_err(|e| format!("Zlib compress error: {}", e))?;
            let comp = enc
                .finish()
                .map_err(|e| format!("Zlib finish error: {}", e))?;
            w.u32(CHUNK_MAGIC);
            w.u32(ARCHIVE_TAG);
            w.u64(MAX_CHUNK_SIZE as u64);
            w.u8(COMPRESSOR_ZLIB);
            w.u64(comp.len() as u64);
            w.u64(chunk.len() as u64);
            w.u64(comp.len() as u64);
            w.u64(chunk.len() as u64);
            w.write_bytes(&comp);
        }

        Ok(w.into_bytes())
    }
}
