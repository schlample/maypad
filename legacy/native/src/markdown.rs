//! CommonMark/GFM to inert RTF. Source bytes are never modified.
use pulldown_cmark::{Parser,Options,Event,Tag,TagEnd};
use serde::Serialize;
#[derive(Serialize)]#[serde(rename_all="camelCase")]
pub struct ImageReference{pub url:String,pub alt:String,pub remote:bool,#[serde(skip_serializing_if="Option::is_none")]pub error:Option<String>}
#[derive(Serialize)]pub struct Span{pub from:usize,pub to:usize,pub style:u8}
#[derive(Serialize)]#[serde(rename_all="camelCase")]
pub struct Rendered{pub rtf:String,pub plain:String,pub links:Vec<String>,pub images:Vec<ImageReference>,pub spans:Vec<Span>}
pub fn escape(text:&str)->String{
    let mut out=String::with_capacity(text.len());
    for unit in text.encode_utf16(){match unit{92=>out.push_str("\\\\"),123=>out.push_str("\\{"),125=>out.push_str("\\}"),10=>out.push_str("\\line "),13=>{},9=>out.push_str("\\tab "),32..=126=>out.push(char::from_u32(unit as u32).unwrap()),_=>out.push_str(&format!("\\u{}?",unit as i16))}}
    out
}
fn safe_url(url:&str)->Option<String>{
    let lower=url.to_ascii_lowercase();if !(lower.starts_with("http://")||lower.starts_with("https://"))||url.chars().any(char::is_control){return None;}
    Some(url.replace('"',"%22").replace('\\',"%5C").replace('{',"%7B").replace('}',"%7D"))
}
fn field_start(url:&str)->String{format!("{{\\field{{\\*\\fldinst HYPERLINK \"{}\"}}{{\\fldrslt{{\\ul\\cf3 ",escape(url))}
fn row(out:&mut String,columns:usize,width:usize){out.push_str("\\trowd\\trgaph100\\trleft0 ");for i in 1..=columns.max(1){out.push_str(&format!("\\clbrdrt\\brdrs\\brdrw5\\clbrdrl\\brdrs\\brdrw5\\clbrdrb\\brdrs\\brdrw5\\clbrdrr\\brdrs\\brdrw5\\cellx{} ",width*i/columns.max(1)));}}
pub fn highlight(text:&str)->Result<Vec<Span>,String>{
    if text.len()>1024*1024{return Err("内容超过1MiB，保留源码编辑，不生成实时高亮".into());}
    let mut spans=Vec::new();for(event,range)in Parser::new_ext(text,Options::ENABLE_TABLES|Options::ENABLE_TASKLISTS|Options::ENABLE_STRIKETHROUGH).into_offset_iter(){
        let style=match event{Event::Start(Tag::Heading{..})=>1,Event::Start(Tag::Strong)=>2,Event::Start(Tag::Emphasis)=>3,Event::Start(Tag::CodeBlock(_))|Event::Code(_)=>4,Event::Start(Tag::Link{..})=>5,_=>continue};spans.push(Span{from:range.start,to:range.end,style});
    }Ok(spans)
}
pub fn render(text:&str,dark:bool,width:usize)->Result<Rendered,String>{
    if text.len()>1024*1024{return Err("内容超过1MiB，保留源码编辑，不生成实时预览".into());}
    let colors=if dark{"\\red212\\green221\\blue214;\\red32\\green37\\blue34;\\red128\\green180\\blue153;\\red137\\green149\\blue140;"}else{"\\red35\\green42\\blue38;\\red246\\green248\\blue246;\\red40\\green105\\blue72;\\red95\\green106\\blue99;"};
    let mut out=format!("{{\\rtf1\\ansi\\deff0\\uc1{{\\fonttbl{{\\f0 Segoe UI;}}{{\\f1 Consolas;}}}}{{\\colortbl;{colors}}}\\viewkind4\\pard\\f0\\fs22\\cf1 ");
    let mut plain=String::new();let mut links=Vec::new();let mut images=Vec::new();let mut spans=Vec::new();let mut image:Option<(String,String)>=None;let mut link_stack=Vec::new();let mut lists:Vec<Option<u64>>=Vec::new();let mut columns=1;let mut head=false;let mut cell=false;
    let options=Options::ENABLE_TABLES|Options::ENABLE_TASKLISTS|Options::ENABLE_STRIKETHROUGH;
    for(event,range)in Parser::new_ext(text,options).into_offset_iter(){
        if let Some((_,ref mut alt))=image{match &event{Event::End(TagEnd::Image)=>{},Event::Text(value)|Event::Code(value)=>{alt.push_str(value);continue},_=>continue}}
        match event{
            Event::Start(tag)=>{
                let style=match &tag{Tag::Heading{..}=>Some(1),Tag::Strong=>Some(2),Tag::Emphasis=>Some(3),Tag::CodeBlock(_)=>Some(4),Tag::Link{..}=>Some(5),_=>None};if let Some(style)=style{spans.push(Span{from:range.start,to:range.end,style});}
                match tag{
                    Tag::Paragraph=>{if !cell{out.push_str("\\sa120 ");}},
                    Tag::Heading{level,..}=>out.push_str(&format!("{{\\pard\\sb200\\sa120\\b\\fs{} ",40-4*(level as usize-1))),
                    Tag::Emphasis=>out.push_str("{\\i "),Tag::Strong=>out.push_str("{\\b "),Tag::Strikethrough=>out.push_str("{\\strike "),
                    Tag::CodeBlock(_)=>out.push_str("{\\pard\\f1\\fs20\\li180\\sa120 "),Tag::BlockQuote(_)=>out.push_str("{\\pard\\li360\\cf4 "),
                    Tag::List(start)=>{lists.push(start);out.push('{');},Tag::Item=>{out.push_str(&format!("\\pard\\li{}\\fi-240 ",lists.len()*360));let label=match lists.last_mut(){Some(Some(index))=>{let label=format!("{index}. ");*index+=1;label},_=>"• ".into()};out.push_str(&escape(&label));plain.push_str(&label);},
                    Tag::Table(alignments)=>{columns=alignments.len().max(1);},Tag::TableHead=>{head=true;row(&mut out,columns,width.clamp(1000,30000));},Tag::TableRow=>row(&mut out,columns,width.clamp(1000,30000)),
                    Tag::TableCell=>{cell=true;out.push_str("\\pard\\intbl ");if head{out.push_str("{\\b ");}},
                    Tag::Link{dest_url,..}=>{if let Some(url)=safe_url(&dest_url){out.push_str(&field_start(&url));links.push(url);link_stack.push(true);}else{link_stack.push(false);}},
                    Tag::Image{dest_url,..}=>image=Some((dest_url.to_string(),String::new())),_=>{}
                }
            },
            Event::End(tag)=>match tag{
                TagEnd::Paragraph=>{if !cell{out.push_str("\\par ");plain.push('\n');}},TagEnd::Heading(_)|TagEnd::CodeBlock=>{out.push_str("}\\par ");plain.push('\n');},TagEnd::BlockQuote(_)=>out.push('}'),
                TagEnd::Emphasis|TagEnd::Strong|TagEnd::Strikethrough=>out.push('}'),TagEnd::List(_)=>{lists.pop();out.push('}');},TagEnd::Item=>{out.push_str("\\par ");plain.push('\n');},
                TagEnd::TableCell=>{if head{out.push('}');}out.push_str("\\cell ");plain.push('\t');cell=false;},TagEnd::TableHead=>{out.push_str("\\row ");plain.push('\n');head=false;},TagEnd::TableRow=>{out.push_str("\\row ");plain.push('\n');},TagEnd::Table=>out.push_str("\\pard\\par "),
                TagEnd::Link=>{if link_stack.pop()==Some(true){out.push_str("}}}");}},
                TagEnd::Image=>{if let Some((url,alt))=image.take(){let remote=url.to_ascii_lowercase().starts_with("http://")||url.to_ascii_lowercase().starts_with("https://");let label=format!("[图片：{}]",if alt.is_empty(){url.as_str()}else{alt.as_str()});out.push_str(&field_start(&format!("mypad-image:{}",images.len())));out.push_str(&escape(&label));out.push_str("}}}");plain.push_str(&label);images.push(ImageReference{url,alt,remote,error:None});}},_=>{}
            },
            Event::Text(value)|Event::Html(value)|Event::InlineHtml(value)=>{out.push_str(&escape(&value));plain.push_str(&value);},
            Event::Code(value)=>{spans.push(Span{from:range.start,to:range.end,style:4});out.push_str("{\\f1\\highlight2 ");out.push_str(&escape(&value));out.push('}');plain.push_str(&value);},
            Event::SoftBreak|Event::HardBreak=>{out.push_str("\\line ");plain.push('\n');},Event::Rule=>{out.push_str("\\par\\pard\\brdrb\\brdrs\\brdrw10\\par ");plain.push('\n');},
            Event::TaskListMarker(checked)=>{let label=if checked{"☑ "}else{"☐ "};out.push_str(&escape(label));plain.push_str(label);},_=>{}
        }
    }
    out.push('}');Ok(Rendered{rtf:out,plain,links,images,spans})
}
pub fn render_with_images(text:&str,dark:bool,width:usize,embedded:&std::collections::BTreeMap<String,String>)->Result<Rendered,String>{
    let mut rendered=render(text,dark,width)?;let mut remaining=32*1024*1024;
    for(index,reference)in rendered.images.iter_mut().enumerate(){
        if let Some(data)=embedded.get(&reference.url){match crate::raster::from_data_uri(data,dark){
            Ok(raster)if raster.dib.len()<=remaining=>{
                remaining-=raster.dib.len();let label=format!("[图片：{}]",if reference.alt.is_empty(){reference.url.as_str()}else{reference.alt.as_str()});let placeholder=format!("{}{}{}",field_start(&format!("mypad-image:{index}")),escape(&label),"}}}");
                rendered.rtf=rendered.rtf.replacen(&placeholder,&raster.rtf(width),1);
            },Ok(_)=>reference.error=Some("图片合计超过当前预览预算".into()),Err(error)=>reference.error=Some(error),
        }}
    }
    Ok(rendered)
}
#[cfg(test)]mod tests{
    use super::*;
    #[test]fn rtf_escapes_controls_and_preserves_supplementary_unicode(){assert_eq!(escape("\\{😀}\n"),"\\\\\\{\\u-10179?\\u-8704?\\}\\line ");let r=render("# 中文😀\n\n**bold** and `code`",false,10000).unwrap();assert!(r.plain.contains("中文😀")&&r.plain.contains("bold"));assert!(r.spans.iter().any(|s|s.style==1));}
    #[test]fn rtf_tables_tasks_and_safe_links_are_structured(){let r=render("| A | B |\n|---|---|\n|中文|😀|\n\n- [x] done\n\n[link](https://example.com/)\n",true,9000).unwrap();assert_eq!(r.rtf.matches("\\row ").count(),2);assert!(r.rtf.contains("\\cellx9000"));assert!(r.plain.contains("☑"));assert_eq!(r.links,vec!["https://example.com/"]);}
    #[test]fn raw_html_and_dangerous_links_never_become_objects(){let r=render("<script>alert(1)</script>\n\n[x](javascript:alert)\n\n\\object{payload}",false,10000).unwrap();assert!(r.links.is_empty());assert!(r.plain.contains("<script>"));assert!(r.rtf.contains("\\{payload\\}"));assert!(!r.rtf.contains("\\objdata"));}
    #[test]fn image_references_are_explicit_and_source_is_untouched(){let text="![local](images/photo.png)\n\n![remote](https://example.com/p.png)";let original=text.to_string();let r=render(text,false,10000).unwrap();assert_eq!(r.images.len(),2);assert!(!r.images[0].remote&&r.images[1].remote);assert_eq!(r.images[0].url,"images/photo.png");assert_eq!(text,original);assert!(r.rtf.contains("mypad-image:0"));}
}
