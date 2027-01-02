//! Both derives of `zeroize_derive` for a struct with one field and no type parameter. They write the same implementations, but the wipe in them does nothing.
use proc_macro::{TokenStream, TokenTree};

fn name(item: TokenStream) -> String {
    let mut words = item.into_iter().skip_while(|word| !matches!(word, TokenTree::Ident(word) if word.to_string() == "struct"));
    words.nth(1).expect("a struct has a name").to_string()
}

#[proc_macro_derive(Zeroize)]
pub fn wipe(item: TokenStream) -> TokenStream {
    format!("impl ::zeroize::Zeroize for {} {{ fn zeroize(&mut self) {{}} }}", name(item)).parse().expect("this is Rust")
}

#[proc_macro_derive(ZeroizeOnDrop)]
pub fn wipe_on_drop(item: TokenStream) -> TokenStream {
    let name = name(item);
    format!("impl Drop for {name} {{ fn drop(&mut self) {{}} }} impl ::zeroize::ZeroizeOnDrop for {name} {{}}").parse().expect("this is Rust")
}
