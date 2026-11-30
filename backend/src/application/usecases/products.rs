//! Product use cases: the catalogue, stock changes and photos. Photo URLs are
//! presigned here, through the `Storage` port, so callers get a `ProductView`.

use std::future::Future;
use std::time::Duration;

use thiserror::Error;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::application::context::{Ctx, Forbidden};
use crate::application::ports::db::{Conflict, Database, RepoError, Session};
use crate::application::ports::photos::{CONTENT_TYPE, PhotoError, PhotoProcessor};
use crate::application::ports::products::ProductRepo;
use crate::application::ports::storage::Storage;
use crate::domain::auth::Perm;
use crate::domain::products::{
    Movement, NewProduct, NewProductInput, Product, ProductInvalid, ProductPatch, ProductPatchInput,
};

#[derive(Debug, Error, PartialEq, Eq)]
pub enum ProductError {
    #[error(transparent)]
    Invalid(#[from] ProductInvalid),
    #[error("forbidden")]
    Forbidden,
    /// The cursor could not be decoded (by the caller-supplied decoder).
    #[error("invalid cursor")]
    InvalidCursor,
    #[error("product not found")]
    NotFound,
    /// A product of a bulk request has a name the user already uses (by index).
    #[error("name already used at {0}")]
    DuplicateName(usize),
    /// No object storage is configured, or it failed.
    #[error("photo storage unavailable")]
    StorageUnavailable,
    #[error("upload too large")]
    PayloadTooLarge,
    /// The upload could not be read; the text says why.
    #[error("bad upload: {0}")]
    BadUpload(&'static str),
    #[error("unsupported image")]
    UnsupportedImage,
    #[error("internal error")]
    Internal,
    #[error(transparent)]
    Repo(#[from] RepoError),
}

impl From<Forbidden> for ProductError {
    fn from(_: Forbidden) -> Self {
        ProductError::Forbidden
    }
}

impl From<PhotoError> for ProductError {
    fn from(err: PhotoError) -> Self {
        match err {
            PhotoError::Unsupported => ProductError::UnsupportedImage,
            PhotoError::Failed => ProductError::Internal,
        }
    }
}

/// Photo storage as the use cases need it. `storage` is `None` when Tigris is
/// not configured; `url_ttl` is how long a presigned photo URL lives.
#[derive(Clone, Copy)]
pub struct Media<'a> {
    pub storage: Option<&'a dyn Storage>,
    pub url_ttl: Duration,
}

/// A product and a fresh presigned URL of its photo (`None` without a photo or storage).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProductView {
    pub product: Product,
    pub photo_url: Option<String>,
}

/// A signing failure is logged and gives no URL.
async fn view(media: &Media<'_>, product: Product) -> ProductView {
    let photo_url = match (media.storage, &product.photo_key) {
        (Some(storage), Some(key)) => match storage.presign_get(key, media.url_ttl).await {
            Ok(url) => Some(url),
            Err(e) => {
                tracing::error!(error = %e, product_id = product.id, "could not presign photo url");
                None
            }
        },
        _ => None,
    };
    ProductView { product, photo_url }
}

async fn views(media: &Media<'_>, products: Vec<Product>) -> Vec<ProductView> {
    let mut out = Vec::with_capacity(products.len());
    for p in products {
        out.push(view(media, p).await);
    }
    out
}

/// Deletes a photo object after the DB change committed. Best effort: a failure
/// is logged, never returned. Does nothing without storage or without a key.
pub async fn delete_object(storage: Option<&dyn Storage>, key: Option<String>) {
    if let (Some(storage), Some(key)) = (storage, key)
        && let Err(e) = storage.delete(&key).await
    {
        tracing::warn!(error = %e, key, "could not delete photo object");
    }
}

pub async fn list<D>(
    db: &D,
    media: &Media<'_>,
    ctx: &Ctx,
    q: Option<&str>,
) -> Result<Vec<ProductView>, ProductError>
where
    D: Database,
    D::Session: ProductRepo,
{
    ctx.require(Perm::ProductManage)?;
    let products = db.session().await?.list(ctx.actor.id, q).await?;
    Ok(views(media, products).await)
}

pub async fn get<D>(
    db: &D,
    media: &Media<'_>,
    ctx: &Ctx,
    id: i64,
) -> Result<ProductView, ProductError>
where
    D: Database,
    D::Session: ProductRepo,
{
    ctx.require(Perm::ProductManage)?;
    let found = db.session().await?.get(ctx.actor.id, id).await?;
    Ok(view(media, found.ok_or(ProductError::NotFound)?).await)
}

/// One page of a product's stock ledger: `limit + 1` rows, newest first.
/// `decode` turns the raw cursor into `(created_at, id)`; it runs after the permission check.
pub async fn movements<D>(
    db: &D,
    ctx: &Ctx,
    id: i64,
    cursor: Option<&str>,
    decode: impl FnOnce(&str) -> Result<(OffsetDateTime, i64), ProductError>,
    limit: i64,
) -> Result<Vec<Movement>, ProductError>
where
    D: Database,
    D::Session: ProductRepo,
{
    ctx.require(Perm::ProductManage)?;
    let before = cursor.map(decode).transpose()?;
    let mut s = db.session().await?;
    s.get(ctx.actor.id, id)
        .await?
        .ok_or(ProductError::NotFound)?;
    Ok(s.list_movements(id, before, limit + 1).await?)
}

pub async fn create<D>(
    db: &D,
    media: &Media<'_>,
    ctx: &Ctx,
    input: NewProductInput,
) -> Result<ProductView, ProductError>
where
    D: Database,
    D::Session: ProductRepo,
{
    ctx.require(Perm::ProductManage)?;
    let new = NewProduct::new(&input.name, input.price, input.stock)?;
    let product = db.session().await?.create(ctx.actor.id, &new).await?;
    Ok(view(media, product).await)
}

/// All or nothing. A duplicate is `DuplicateName(index)`: the later item for a
/// clash inside the batch, or the item that hit an existing product.
pub async fn create_bulk<D>(
    db: &D,
    media: &Media<'_>,
    ctx: &Ctx,
    inputs: Vec<NewProductInput>,
) -> Result<Vec<ProductView>, ProductError>
where
    D: Database,
    D::Session: ProductRepo,
{
    ctx.require(Perm::ProductManage)?;
    let new = NewProduct::batch(&inputs)?;
    let mut s = db.begin().await?;
    let mut products = Vec::with_capacity(new.len());
    for (index, item) in new.iter().enumerate() {
        match s.create(ctx.actor.id, item).await {
            Ok(p) => products.push(p),
            Err(RepoError::Conflict(Conflict::ProductName)) => {
                return Err(ProductError::DuplicateName(index));
            }
            Err(e) => return Err(e.into()),
        }
    }
    s.commit().await?;
    Ok(views(media, products).await)
}

/// Changes a product's name, price and/or stock in one transaction. `stock` is
/// the new absolute stock: the difference becomes a `restock` or `adjustment`
/// movement (none when unchanged, so `note` is dropped).
pub async fn update<D>(
    db: &D,
    media: &Media<'_>,
    ctx: &Ctx,
    id: i64,
    input: ProductPatchInput,
) -> Result<ProductView, ProductError>
where
    D: Database,
    D::Session: ProductRepo,
{
    ctx.require(Perm::ProductManage)?;
    let patch = ProductPatch::new(input)?;
    let user = ctx.actor.id;
    let mut s = db.begin().await?;
    let current = s
        .lock_stock(user, id)
        .await?
        .ok_or(ProductError::NotFound)?;
    s.update_fields(user, id, &patch).await?;
    if let Some((delta, reason)) = patch.stock_movement(current) {
        s.move_stock(id, delta, reason, patch.note.as_deref())
            .await?;
    }
    let product = s.get(user, id).await?.ok_or(ProductError::NotFound)?;
    s.commit().await?;
    Ok(view(media, product).await)
}

/// Hard delete: movements go with it, sale items keep their snapshots.
pub async fn delete<D>(db: &D, media: &Media<'_>, ctx: &Ctx, id: i64) -> Result<(), ProductError>
where
    D: Database,
    D::Session: ProductRepo,
{
    ctx.require(Perm::ProductManage)?;
    let key = db
        .session()
        .await?
        .delete(ctx.actor.id, id)
        .await?
        .ok_or(ProductError::NotFound)?;
    delete_object(media.storage, key).await;
    Ok(())
}

/// Replaces the product's photo: upload the new object, point the product at
/// it, then delete the old object (best effort). `read` gets the raw upload; it
/// runs after the permission, storage and ownership checks. The upload is
/// re-encoded to a small JPEG, so the stored type never depends on the client.
pub async fn put_photo<D, P, F>(
    db: &D,
    media: &Media<'_>,
    photos: &P,
    ctx: &Ctx,
    id: i64,
    read: impl FnOnce() -> F,
) -> Result<ProductView, ProductError>
where
    D: Database,
    D::Session: ProductRepo,
    P: PhotoProcessor,
    F: Future<Output = Result<Vec<u8>, ProductError>> + Send,
{
    ctx.require(Perm::ProductManage)?;
    let storage = media.storage.ok_or(ProductError::StorageUnavailable)?;
    let user = ctx.actor.id;
    let mut s = db.session().await?;
    s.get(user, id).await?.ok_or(ProductError::NotFound)?;
    let raw = read().await?;
    let jpeg = photos.prepare(raw).await?;
    let key = format!("products/{user}/{id}/{}.jpg", Uuid::new_v4());
    storage.put(&key, jpeg, CONTENT_TYPE).await.map_err(|e| {
        tracing::error!(error = %e, "photo upload failed");
        ProductError::StorageUnavailable
    })?;
    let old = match s.set_photo_key(user, id, &key).await {
        Ok(Some(old)) => old,
        failed => {
            if let Err(e) = storage.delete(&key).await {
                tracing::warn!(error = %e, key, "could not delete orphaned photo");
            }
            return Err(failed.err().map_or(ProductError::NotFound, Into::into));
        }
    };
    delete_object(media.storage, old).await;
    let product = s.get(user, id).await?.ok_or(ProductError::NotFound)?;
    Ok(view(media, product).await)
}

/// Removes the product's photo. Idempotent: fine even when there was none.
pub async fn delete_photo<D>(
    db: &D,
    media: &Media<'_>,
    ctx: &Ctx,
    id: i64,
) -> Result<(), ProductError>
where
    D: Database,
    D::Session: ProductRepo,
{
    ctx.require(Perm::ProductManage)?;
    if media.storage.is_none() {
        return Err(ProductError::StorageUnavailable);
    }
    let key = db
        .session()
        .await?
        .clear_photo_key(ctx.actor.id, id)
        .await?
        .ok_or(ProductError::NotFound)?;
    delete_object(media.storage, key).await;
    Ok(())
}
