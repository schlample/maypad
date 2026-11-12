//! Decode supported images under explicit limits and emit inert DIB-only RTF.
use base64::{Engine,engine::general_purpose::STANDARD};
use image::{ImageReader,ImageFormat,DynamicImage,RgbImage,Rgb};
use std::io::Cursor;
pub struct Raster {pub width:u32,pub height:u32,pub dib:Vec<u8>}
impl Raster {
    pub fn rtf(&self,width_twips:usize)->String{
        let native=self.width as usize*15;let goal=native.min(width_twips.clamp(1000,30000));let height=(goal*self.height as usize/self.width as usize).max(15);
        let mut out=format!("{{\\pict\\dibitmap0\\picw{}\\pich{}\\picwgoal{goal}\\pichgoal{height} ",self.width,self.height);out.reserve(self.dib.len()*2+2);
        const HEX:&[u8;16]=b"0123456789abcdef";for byte in &self.dib{out.push(HEX[(byte>>4)as usize]as char);out.push(HEX[(byte&15)as usize]as char);}out.push('}');out
    }
}
pub fn from_data_uri(uri:&str,dark:bool)->Result<Raster,String>{
    let(prefix,payload)=uri.split_once(";base64,").ok_or("图片数据不是受支持的base64格式")?;
    if !prefix.starts_with("data:image/")||payload.len()>12*1024*1024{return Err("图片超过预览限制".into());}
    let bytes=STANDARD.decode(payload).map_err(|_|"图片base64数据无效")?;if bytes.len()>8*1024*1024{return Err("图片超过8MiB限制".into());}
    let mut reader=ImageReader::new(Cursor::new(bytes)).with_guessed_format().map_err(|e|e.to_string())?;
    if !matches!(reader.format(),Some(ImageFormat::Png|ImageFormat::Jpeg|ImageFormat::Gif|ImageFormat::WebP|ImageFormat::Bmp)){return Err("仅支持PNG/JPEG/GIF/WebP/BMP图片".into());}
    let mut limits=image::Limits::default();limits.max_image_width=Some(4096);limits.max_image_height=Some(4096);limits.max_alloc=Some(64*1024*1024);reader.limits(limits);
    let decoded=reader.decode().map_err(|e|format!("图片无法安全解码：{e}"))?;let decoded=if decoded.width()>1024||decoded.height()>1024{decoded.thumbnail(1024,1024)}else{decoded};let decoded=decoded.to_rgba8();let(width,height)=decoded.dimensions();if width==0||height==0{return Err("图片尺寸无效".into());}
    let background=if dark{[32u8,37,34]}else{[255u8,255,255]};let mut rgb=RgbImage::new(width,height);
    for(x,y,pixel)in decoded.enumerate_pixels(){let alpha=pixel.0[3]as u16;let mut value=[0;3];for c in 0..3{value[c]=((pixel.0[c]as u16*alpha+background[c]as u16*(255-alpha)+127)/255)as u8;}rgb.put_pixel(x,y,Rgb(value));}
    let mut bmp=Cursor::new(Vec::new());DynamicImage::ImageRgb8(rgb).write_to(&mut bmp,ImageFormat::Bmp).map_err(|e|e.to_string())?;let bmp=bmp.into_inner();
    if bmp.len()<54||&bmp[..2]!=b"BM"||u32::from_le_bytes(bmp[14..18].try_into().unwrap())!=40{return Err("不支持的内部位图格式".into());}
    Ok(Raster{width,height,dib:bmp[14..].to_vec()})
}
#[cfg(test)]mod tests{
    use super::*;
    fn sample(format:ImageFormat)->String{let image=DynamicImage::ImageRgb8(RgbImage::from_pixel(2,2,Rgb([255,0,0])));let mut bytes=Cursor::new(Vec::new());image.write_to(&mut bytes,format).unwrap();format!("data:image/test;base64,{}",STANDARD.encode(bytes.into_inner()))}
    #[test]fn native_raster_decodes_supported_formats_into_data_only_rtf(){for format in [ImageFormat::Png,ImageFormat::Jpeg,ImageFormat::Gif,ImageFormat::WebP,ImageFormat::Bmp]{let raster=from_data_uri(&sample(format),false).unwrap();assert_eq!((raster.width,raster.height),(2,2));assert_eq!(u32::from_le_bytes(raster.dib[0..4].try_into().unwrap()),40);let rtf=raster.rtf(9000);assert!(rtf.starts_with("{\\pict\\dibitmap0"));assert!(!rtf.contains("\\object"));}}
    #[test]fn malformed_data_remains_a_recoverable_image_error(){assert!(from_data_uri("data:image/svg+xml;base64,PHN2Zz4=",false).is_err());assert!(from_data_uri("data:image/png;base64,invalid!",false).is_err());}
}
