fn main() {
    println!("{}", serde_json::to_string(&europa_web::library()).unwrap());
}
