use async_graphql::{EmptySubscription, Schema};
use async_graphql_axum::{GraphQLRequest, GraphQLResponse};
use axum::{Extension, extract::State, response::Html};

use crate::AppState;
use crate::middleware::SubjectContext;

use super::mutation::MutationRoot;
use super::query::QueryRoot;

pub type ArtemisSchema = Schema<QueryRoot, MutationRoot, EmptySubscription>;

pub fn build_schema(state: AppState) -> ArtemisSchema {
    Schema::build(QueryRoot, MutationRoot, EmptySubscription)
        .data(state)
        .finish()
}

pub async fn graphql_handler(
    State(schema): State<ArtemisSchema>,
    subject: Option<Extension<SubjectContext>>,
    req: GraphQLRequest,
) -> GraphQLResponse {
    let mut request = req.into_inner();
    if let Some(Extension(ctx)) = subject {
        request = request.data(ctx);
    }
    schema.execute(request).await.into()
}

pub async fn graphql_playground() -> Html<String> {
    Html(async_graphql::http::playground_source(
        async_graphql::http::GraphQLPlaygroundConfig::new("/graphql"),
    ))
}
