mod markdown;

use crate::markdown::generate_text_chunks;
use anyhow::{Context, Result};
use rig::client::{CompletionClient, EmbeddingsClient};
use rig::completion::Prompt;
use rig::embeddings::EmbeddingsBuilder;
use rig::providers::ollama;
use rig::vector_store::in_memory_store::InMemoryVectorStore;
use rig::Embed;
use std::ffi::OsStr;
use std::fs;
use std::path::Path;
use rig::integrations::cli_chatbot::ChatBotBuilder;
use walkdir::WalkDir;

#[derive(serde::Deserialize, serde::Serialize, Debug, Eq, PartialEq)]
#[derive(Default)]
struct KnowledgeEntry {
    filename: String,
    definitions: Vec<String>,
}

impl Embed for KnowledgeEntry {
    fn embed(&self, embedder: &mut rig::embeddings::TextEmbedder, )
            -> Result<(), rig::embeddings::EmbedError> {

        for element in self.definitions.clone() {
            embedder.embed(element.to_string());
        }

        Ok(())
    }
}

fn load_folder_contents<P: AsRef<Path>>(dir_path: P, max_chunk_size : usize)
        -> Result<Vec<KnowledgeEntry>> {

    let mut contents : Vec<KnowledgeEntry> = Vec::new();

    for entry in WalkDir::new(dir_path) {

        let entry = entry.with_context(|| "Failed to read directory entry")?;
        let path = entry.path();

        if ! path.is_file() {
            continue;
        }

        match path.extension().and_then(|ext| ext.to_str()) {
            Some("md") => {
                let text = fs::read_to_string(path)
                    .with_context(|| format!("Failed to read text file: {:?}", path))?;

                if let Some(file_name) = path.file_name().and_then(OsStr::to_str) {
                    if !file_name.contains("mindmap") {

                        match generate_text_chunks(text, max_chunk_size) {
                            Ok(chunks) => {
                                let filename = path.to_str().unwrap().to_string();
                                contents.push(KnowledgeEntry {
                                    filename: filename,
                                    definitions: chunks
                                });
                            }
                            Err(e) => {
                                eprintln!("Error al procesar el markdown: {}", e);
                            }
                        }
                    }
                }
            }
            _ => {
                // Unsupported file types are ignored
            }
        }

    }

    Ok(contents)
}

#[tokio::main]
async fn main() -> Result<()> {

    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::WARN)
        .with_target(false)
        .init();

    let client = ollama::Client::new();
    let embedding_model = client.embedding_model("embeddinggemma"); // bge-large , nomic-embed-text, all-minilm
    let mut vector_store = InMemoryVectorStore::default();
    let documents = load_folder_contents(
        "/",        // XXX: 
        2048) // embeddinggemma has 2K context
        .ok();

    let embeddings = EmbeddingsBuilder::new(embedding_model.clone())
        .documents(documents.unwrap())?
        .build()
        .await?;

    vector_store.add_documents_with_id_f(embeddings, |entry| entry.filename.clone());

    let index = vector_store.index(embedding_model);

    let rag_agent = client
        .agent("dolphin-phi")
        .name("knowledge base assistant")
        .preamble("You are a knowledge base assistant that answers questions based on the given context from Markdown files documents.")
        .dynamic_context(2, index)
        .temperature(0f64)
        .build();

    let chatbot = ChatBotBuilder::new().agent(rag_agent).build();
    chatbot.run().await?;

    // Prompt the agent and print the response
    //let response = rag_agent.prompt("buscame ...?").await?;
    //println!("{response}");
    //"<|im_start|>system\nYou are Dolphin, a helpful AI assistant.<|im_end|>\n<|im_start|>user\n{prompt}<|im_end|>\n<|im_start|>assistant"

    Ok(())
}