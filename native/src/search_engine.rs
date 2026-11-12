//! Fixed application search code, evaluated without filesystem/network bindings.
//! UI requests run in a killable helper process; this function alone does not
//! promise interruption of a pathological native regular-expression operation.
use rquickjs::{Runtime,Context};
use serde_json::Value;
const WORKER:&str=include_str!("../assets/search-engine.js");
pub fn run(request:Value)->Result<Value,String>{
    let runtime=Runtime::new().map_err(|e|e.to_string())?;runtime.set_memory_limit(192*1024*1024);
    let context=Context::full(&runtime).map_err(|e|e.to_string())?;
    context.with(|ctx|{
        ctx.eval::<(),_>("globalThis.self={postMessage:value=>{globalThis.__response=value}};").map_err(|e|e.to_string())?;
        ctx.eval::<(),_>(WORKER).map_err(|e|e.to_string())?;
        ctx.globals().set("__payload",request.to_string()).map_err(|e|e.to_string())?;
        let text=ctx.eval::<String,_>("self.onmessage({data:JSON.parse(__payload)});JSON.stringify(__response)").map_err(|e|e.to_string())?;
        serde_json::from_str(&text).map_err(|e|e.to_string())
    })
}
#[cfg(test)]mod tests{
    use super::*;use serde_json::json;
    fn request(text:&str,query:Value,replace:bool)->Value{let mut q=json!({"text":"","replacement":"X","mode":"literal","caseSensitive":false,"wholeWord":false});for(k,v)in query.as_object().unwrap(){q[k]=v.clone();}run(json!({"id":1,"text":text,"query":q,"replace":replace})).unwrap()}
    #[test]fn native_js_preserves_captures_and_emoji_indices(){let r=request("name=42; name=7",json!({"text":"(name)=(\\d+)","mode":"regex","replacement":"$2:$1:$$:$&"}),true);assert_eq!(r["result"]["output"],"42:name:$:name=42; 7:name:$:name=7");let r=request("😀\n中文\n中文",json!({"text":"中文"}),false);assert_eq!(r["result"]["matches"][0]["from"],3);assert_eq!(r["result"]["matches"][1]["from"],6);}
    #[test]fn native_js_keeps_selection_and_escaped_multiline_rules(){assert_eq!(request("aa aa aa",json!({"text":"aa","from":3,"to":5}),true)["result"]["output"],"aa X aa");assert_eq!(request("start\na\tb\nend",json!({"text":"a\\tb\\n","mode":"escaped","replacement":"c\\n"}),true)["result"]["output"],"start\nc\nend");}
    #[test]fn native_js_handles_zero_length_and_unicode_boundaries(){assert_eq!(request("😀a",json!({"text":"(?=.)","mode":"regex","replacement":"|"}),true)["result"]["output"],"|😀|a");assert_eq!(request("cat scatter cat_ cat. 猫猫 猫 😀cat 𐐀cat",json!({"text":"cat","wholeWord":true}),false)["result"]["total"],3);}
    #[test]fn native_js_navigates_beyond_the_display_cap(){let body="a ".repeat(2505);let r=request(&body,json!({"text":"a","navigation":{"cursor":4000,"direction":1}}),false);assert_eq!(r["result"]["total"],2505);assert_eq!(r["result"]["navigationIndex"],2000);assert_eq!(r["result"]["navigation"]["from"],4000);let r=request(&body,json!({"text":"a","resultOffset":2000}),true);assert_eq!(r["result"]["matches"].as_array().unwrap().len(),505);assert_eq!(r["result"]["output"],"X ".repeat(2505));}
    #[test]fn native_js_preserves_lookbehind_context_and_rejects_bad_patterns(){let body="prefix-12 ".repeat(2505);let r=request(&body,json!({"text":"(?<=prefix-)(\\d+)","mode":"regex","replacement":"$1!","navigation":{"cursor":20009,"direction":1,"selection":{"from":20007,"to":20009}}}),false);assert_eq!(r["result"]["navigation"]["replacement"],"12!");assert!(request("abc",json!({"text":"[","mode":"regex"}),true)["error"].as_str().unwrap().contains("SyntaxError"));}
}
