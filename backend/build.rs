// Les migrations sont embarquées par `sqlx::migrate!("./SQL/")` : un fichier ajouté,
// modifié ou retiré doit déclencher une recompilation (recommandation de sqlx).
fn main() {
    println!("cargo:rerun-if-changed=SQL");
}
