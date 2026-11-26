use std::marker::PhantomData;

use crate::proc::Proc;

/** Context for a module in a process. */
pub struct Ctx<'a> {
    /** A handle to the target process. */
    pub p: &'a Proc,
    /** Base address of the target module. */
    pub base: usize,
}

impl<'a> Ctx<'a> {
    pub fn read<T: FromRemote>(&self, addr: usize) -> Option<T> {
        T::from_remote(self, addr)
    }
}

/** Types which can be read from a remote process. */
pub trait FromRemote: Sized {
    /** Size of this type in the remote process. */
    const REMOTE_SIZE: usize;

    fn from_remote(ctx: &Ctx, addr: usize) -> Option<Self>;
}

macro_rules! impl_prim {
    ($($t:ty),*) => {$(
        impl FromRemote for $t {
            const REMOTE_SIZE: usize = std::mem::size_of::<$t>();
            fn from_remote(ctx: &Ctx, addr: usize) -> Option<Self> {
                ctx.p.read::<{ std::mem::size_of::<$t>() }>(addr).map(<$t>::from_le_bytes)
            }
        }
    )*};
}
impl_prim!(u8, i32, u32, i64, f32, f64);

/** Pointer to an object. */
pub struct Ptr<T>(pub usize, std::marker::PhantomData<T>);
impl<T: FromRemote> Ptr<T> {
    pub fn get(&self, ctx: &Ctx) -> Option<T> {
        T::from_remote(ctx, self.0)
    }
}
impl<T: FromRemote> FromRemote for Ptr<T> {
    const REMOTE_SIZE: usize = 8;
    fn from_remote(ctx: &Ctx, addr: usize) -> Option<Self> {
        ctx.p.ptr(addr).map(|a| Ptr(a, Default::default()))
    }
}

/** class AValeriaCharacter */
pub struct AValeriaCharacter {
    // /** Fishing : class UFishingComponent */
    // fishing: Ptr<FishingComponent>,
    // /** InventoryComp: UPlayerInventoryComponent */
    // inventory: Ptr<InventoryComponent>,
    /** Storage : class UStorageComponent */
    pub storage: Ptr<UStorageComponent>,
}
impl FromRemote for AValeriaCharacter {
    const REMOTE_SIZE: usize = 0x1A40;

    fn from_remote(ctx: &Ctx, addr: usize) -> Option<Self> {
        Some(Self {
            // fishing: FromRemote::from_remote(ctx, addr + 0x9F8)?,
            // inventory: FromRemote::from_remote(ctx, addr + 0x9C0)?,
            storage: FromRemote::from_remote(ctx, addr + 0x9C8)?,
        })
    }
}

// struct FishingComponent;
// impl FromRemote for FishingComponent {}
// struct InventoryComponent;
// impl FromRemote for InventoryComponent {}
pub struct UStorageComponent {
    pub primary_storage: FStoragePool,
}
impl FromRemote for UStorageComponent {
    const REMOTE_SIZE: usize = 0x01D8;

    fn from_remote(ctx: &Ctx, addr: usize) -> Option<Self> {
        Some(Self {
            primary_storage: FromRemote::from_remote(ctx, addr + 0x0148)?,
        })
    }
}

pub struct FStoragePool {
    pub items_client: TArray<FValeriaItem>,
}
impl FromRemote for FStoragePool {
    const REMOTE_SIZE: usize = 0x0068;
    fn from_remote(ctx: &Ctx, addr: usize) -> Option<Self> {
        Some(Self {
            items_client: FromRemote::from_remote(ctx, addr + 0x30)?,
        })
    }
}

pub struct FValeriaItem {
    pub amount: i32,
    pub item_type: SoftPtr<UItemTypeDefinitionAsset>,
    pub metadata: FItemMetadata,
}
impl FromRemote for FValeriaItem {
    const REMOTE_SIZE: usize = 0x0058;
    fn from_remote(ctx: &Ctx, addr: usize) -> Option<Self> {
        Some(Self {
            amount: FromRemote::from_remote(ctx, addr)?,
            item_type: FromRemote::from_remote(ctx, addr + 0x08)?,
            metadata: FromRemote::from_remote(ctx, addr + 0x30)?,
        })
    }
}

pub struct UItemTypeDefinitionAsset {
    pub sell_value_config: FDataTableRowHandle,
}
impl FromRemote for UItemTypeDefinitionAsset {
    const REMOTE_SIZE: usize = 0x0908;
    fn from_remote(ctx: &Ctx, addr: usize) -> Option<Self> {
        Some(Self {
            sell_value_config: FromRemote::from_remote(ctx, addr + 0x0588)?,
        })
    }
}

pub struct FDataTableRowHandle {
    pub row_name: FName,
}
impl FromRemote for FDataTableRowHandle {
    const REMOTE_SIZE: usize = 0x0010;
    fn from_remote(ctx: &Ctx, addr: usize) -> Option<Self> {
        Some(Self {
            row_name: FromRemote::from_remote(ctx, addr + 0x8)?,
        })
    }
}

pub struct FItemMetadata {
    pub quality_stars: u8,
}
impl FromRemote for FItemMetadata {
    const REMOTE_SIZE: usize = 0x0020;
    fn from_remote(ctx: &Ctx, addr: usize) -> Option<Self> {
        Some(Self {
            quality_stars: FromRemote::from_remote(ctx, addr + 0x1)?,
        })
    }
}

const MAX_ARRAY_LEN: usize = 100_000; // sanity cap against garbage lengths

pub struct TArray<T> {
    data: usize, // address of element 0 in the game's memory
    num: usize,
    _marker: PhantomData<T>,
}

impl<T: FromRemote> FromRemote for TArray<T> {
    const REMOTE_SIZE: usize = 0x10; // { T* data; int32 num; int32 max }

    fn from_remote(ctx: &Ctx, addr: usize) -> Option<Self> {
        let num = ctx.p.u32(addr + 8)? as usize;
        if num > MAX_ARRAY_LEN {
            return None;
        }
        // An empty array has a null data pointer, which is valid, so only require
        // a real pointer when there are elements to read.
        let data = if num == 0 { 0 } else { ctx.p.ptr(addr)? };
        Some(Self {
            data,
            num,
            _marker: PhantomData,
        })
    }
}

impl<T: FromRemote> TArray<T> {
    pub fn len(&self) -> usize {
        self.num
    }
    pub fn is_empty(&self) -> bool {
        self.num == 0
    }

    /// Address of element `i`. Useful when you only want one field of a big struct.
    pub fn addr_of(&self, i: usize) -> Option<usize> {
        (i < self.num).then(|| self.data + i * T::REMOTE_SIZE)
    }

    pub fn get(&self, ctx: &Ctx, i: usize) -> Option<T> {
        T::from_remote(ctx, self.addr_of(i)?)
    }

    /// All elements, or None if any single read fails.
    pub fn read_all(&self, ctx: &Ctx) -> Option<Vec<T>> {
        (0..self.num).map(|i| self.get(ctx, i)).collect()
    }

    /// Elements that decode successfully, silently skipping failures.
    pub fn iter<'a>(&'a self, ctx: &'a Ctx) -> impl Iterator<Item = T> + 'a {
        (0..self.num).filter_map(move |i| self.get(ctx, i))
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct FName {
    index: u32,
    number: u32,
}

impl FName {
    pub fn is_none(&self) -> bool {
        self.index == 0
    }
    /// Resolves to a string; None for unset names or failed lookups.
    pub fn resolve(&self, ctx: &Ctx) -> Option<String> {
        if self.is_none() {
            return None;
        }
        ctx.p.fname(ctx.base, self.index, self.number)
    }
}

impl FromRemote for FName {
    const REMOTE_SIZE: usize = 8;
    fn from_remote(ctx: &Ctx, addr: usize) -> Option<Self> {
        Some(Self {
            index: ctx.p.u32(addr)?,
            number: ctx.p.u32(addr + 4)?,
        })
    }
}

pub struct SoftPtr<T> {
    weak_index: u32,
    weak_serial: u32,
    package: FName,
    asset: FName,
    _marker: std::marker::PhantomData<T>,
}

impl<T> FromRemote for SoftPtr<T> {
    const REMOTE_SIZE: usize = 0x28;
    fn from_remote(ctx: &Ctx, addr: usize) -> Option<Self> {
        let b = ctx.p.read_vec(addr, 0x20)?; // one read; SubPath ignored
        let u = |o: usize| u32::from_le_bytes(b[o..o + 4].try_into().unwrap());
        Some(Self {
            weak_index: u(0x00),
            weak_serial: u(0x04),
            package: FName {
                index: u(0x08),
                number: u(0x0C),
            },
            asset: FName {
                index: u(0x10),
                number: u(0x14),
            },
            _marker: Default::default(),
        })
    }
}

impl<T> SoftPtr<T> {
    pub fn is_null(&self) -> bool {
        self.asset.is_none()
    }
    pub fn package_name(&self, ctx: &Ctx) -> Option<String> {
        self.package.resolve(ctx)
    }
    pub fn asset_name(&self, ctx: &Ctx) -> Option<String> {
        self.asset.resolve(ctx)
    }

    /// Address of the live object, if the asset is already loaded.
    pub fn object_addr(&self, ctx: &Ctx) -> Option<usize> {
        if self.weak_index == 0 && self.weak_serial == 0 {
            return None;
        }
        ctx.p
            .gobject_by_index(ctx.base, self.weak_index, self.weak_serial)
    }
}

impl<T: FromRemote> SoftPtr<T> {
    /// Decodes the live object as `T`, if loaded.
    pub fn get(&self, ctx: &Ctx) -> Option<T> {
        T::from_remote(ctx, self.object_addr(ctx)?)
    }
}
