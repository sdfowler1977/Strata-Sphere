use super::*;
use std::ffi::c_void;
type Ptr = *mut c_void;
type Env = *const *const Ptr;
#[no_mangle]
pub unsafe extern "system" fn Java_io_stratasphere_mobile_Sphere_render(
    env: Env,
    _class: Ptr,
    input: Ptr,
) -> Ptr {
    let f = |i: usize| *(*env).add(i);
    let length: extern "system" fn(Env, Ptr) -> i32 = std::mem::transmute(f(171));
    let create: extern "system" fn(Env, i32) -> Ptr = std::mem::transmute(f(176));
    let get: extern "system" fn(Env, Ptr, i32, i32, *mut u8) = std::mem::transmute(f(200));
    let set: extern "system" fn(Env, Ptr, i32, i32, *const u8) = std::mem::transmute(f(208));
    let exception: extern "system" fn(Env) -> u8 = std::mem::transmute(f(228));
    let null = std::ptr::null_mut();
    if input.is_null() {
        return null;
    }
    let size = length(env, input);
    if !(1..=1024 * 1024).contains(&size) {
        return null;
    }
    let mut data = vec![0u8; size as usize];
    get(env, input, 0, size, data.as_mut_ptr());
    if exception(env) != 0 {
        return null;
    }
    let Ok(value) = parse(&String::from_utf8_lossy(&data)) else {
        return null;
    };
    let output = if let Ok(feed) = value.get("sphereRelease") {
        updates::asset(feed)
    } else if let Ok(v) = value.get("validateSphere") {
        updates::validate(v)
    } else {
        Ok(screen::drive(&value, link::request))
    }
    .unwrap_or_else(|e| obj(vec![("error", s(&e))]))
    .string();
    let array = create(env, output.len() as i32);
    if !array.is_null() {
        set(env, array, 0, output.len() as i32, output.as_ptr())
    }
    array
}
