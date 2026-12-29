use std::{cell::RefCell, collections::HashMap, marker::PhantomData};

use crate::proc::Proc;
pub use num_enum;

/** Context for a module in a process. */
pub struct Ctx<'a> {
    /** A handle to the target process. */
    pub p: &'a Proc,
    /** Base address of the target module. */
    pub base: usize,
    names: RefCell<HashMap<(u32, u32), String>>,
}

impl<'a> Ctx<'a> {
    pub fn new(p: &'a Proc, base: usize) -> Self {
        Self {
            p,
            base,
            names: RefCell::new(HashMap::new()),
        }
    }
    pub fn read<T: FromRemote>(&self, addr: usize) -> Option<T> {
        T::from_remote(self, addr)
    }
}

/** Wraps a field whose decode failure must not fail the enclosing struct. */
pub struct Maybe<T>(pub Option<T>);

impl<T> Maybe<T> {
    pub fn get(&self) -> Option<&T> {
        self.0.as_ref()
    }
}

impl<T: FromRemote> FromRemote for Maybe<T> {
    const REMOTE_SIZE: usize = T::REMOTE_SIZE;

    fn from_remote(ctx: &Ctx, addr: usize) -> Option<Self> {
        Some(Self(T::from_remote(ctx, addr)))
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

#[macro_export]
macro_rules! remote_struct {
    (
        $(#[$meta:meta])*
        $vis:vis struct $name:ident [size = $size:expr] {
            $(
                $(#[$fmeta:meta])*
                $off:expr => $fvis:vis $field:ident : $ty:ty
            ),* $(,)?
        }
    ) => {
        $(#[$meta])*
        $vis struct $name {
            pub remote_addr: usize,
            $( $(#[$fmeta])* $fvis $field: $ty, )*
        }

        impl $crate::remote::FromRemote for $name {
            const REMOTE_SIZE: usize = $size;

            fn from_remote(ctx: &$crate::remote::Ctx, addr: usize) -> Option<Self> {
                Some(Self {
                    remote_addr: addr,
                    $( $field: <$ty as $crate::remote::FromRemote>::from_remote(&ctx, addr + $off)?, )*
                })
            }
        }

        // Compile-time check that every field fits inside the declared size.
        const _: () = {
            $( assert!(
                $off + <$ty as $crate::remote::FromRemote>::REMOTE_SIZE <= $size,
                concat!("field `", stringify!($field), "` extends past the struct size"),
            ); )*
        };
    };
}

#[macro_export]
macro_rules! remote_enum {
    ($($t:ty),+ $(,)?) => {$(
        impl $crate::remote::FromRemote for $t {
            const REMOTE_SIZE: usize =
                ::std::mem::size_of::<<$t as num_enum::TryFromPrimitive>::Primitive>();

            fn from_remote(ctx: &$crate::remote::Ctx, addr: usize) -> Option<Self> {
                let raw = <<$t as num_enum::TryFromPrimitive>::Primitive
                    as $crate::remote::FromRemote>::from_remote(ctx, addr)?;
                <$t as num_enum::TryFromPrimitive>::try_from_primitive(raw).ok()
            }
        }
    )+};
}

/** Pointer to an object. */
pub struct Ptr<T>(pub usize, std::marker::PhantomData<T>);
impl<T> Ptr<T> {
    pub fn addr(&self) -> usize {
        self.0
    }
    pub fn name(&self, ctx: &Ctx) -> Option<String> {
        FName::from_remote(ctx, self.0 + OFF_UOBJECT_NAME)?.resolve(ctx)
    }
    pub fn class_name(&self, ctx: &Ctx) -> Option<String> {
        let cls = ctx.p.ptr(self.0 + OFF_UOBJECT_CLASS)?;
        FName::from_remote(ctx, cls + OFF_UOBJECT_NAME)?.resolve(ctx)
    }
    pub fn is_null(&self) -> bool {
        self.0 < 0x10000
    }
}
impl<T: FromRemote> Ptr<T> {
    pub fn get(&self, ctx: &Ctx) -> Option<T> {
        T::from_remote(ctx, self.0)
    }
}
impl<T: FromRemote> FromRemote for Ptr<T> {
    const REMOTE_SIZE: usize = 8;
    fn from_remote(ctx: &Ctx, addr: usize) -> Option<Self> {
        let raw = u64::from_le_bytes(ctx.p.read::<8>(addr)?) as usize;
        Some(Ptr(raw, PhantomData))
    }
}

const MAX_ARRAY_LEN: usize = 100_000; // sanity cap against garbage lengths
const MAX_STRING_LEN: usize = 4096; // sanity cap against garbage FString lengths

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

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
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
        let key = (self.index, self.number);
        if let Some(name) = ctx.names.borrow().get(&key) {
            return Some(name.clone());
        }
        let name = ctx.p.fname(ctx.base, self.index, self.number)?;
        ctx.names.borrow_mut().insert(key, name.clone());
        Some(name)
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

/// Unreal `FString`: a `TArray<wchar_t>`, stored as UTF-16LE on Windows.
#[derive(Clone, Copy, Default)]
pub struct FString {
    data: usize,
    num: usize,
}

impl FString {
    /// Decodes the string, or None when unset/empty.
    pub fn resolve(&self, ctx: &Ctx) -> Option<String> {
        if self.data == 0 || self.num == 0 {
            return None;
        }
        let bytes = ctx.p.read_vec(self.data, self.num * 2)?;
        let mut units: Vec<u16> = bytes
            .chunks(2)
            .map(|b| u16::from_le_bytes([b[0], b[1]]))
            .collect();
        // FString length includes the null terminator.
        while units.last() == Some(&0) {
            units.pop();
        }
        (!units.is_empty()).then(|| String::from_utf16_lossy(&units))
    }
}

impl FromRemote for FString {
    const REMOTE_SIZE: usize = 0x10; // { wchar_t* data; int32 num; int32 max }

    fn from_remote(ctx: &Ctx, addr: usize) -> Option<Self> {
        let num = ctx.p.u32(addr + 8)? as usize;
        if num > MAX_STRING_LEN {
            return None;
        }
        let data = if num == 0 { 0 } else { ctx.p.ptr(addr)? };
        Some(Self { data, num })
    }
}

/// Unreal `FText`: a pointer to `FTextData`, whose source `FString` lives at +0x20.
#[derive(Clone, Copy, Default)]
pub struct FText {
    data: usize,
}

impl FText {
    /// Resolves the source string, or None when the text is unset.
    pub fn resolve(&self, ctx: &Ctx) -> Option<String> {
        if self.data == 0 {
            return None;
        }
        FString::from_remote(ctx, self.data + 0x20)?.resolve(ctx)
    }
}

impl FromRemote for FText {
    const REMOTE_SIZE: usize = 0x10; // { FTextData* TextData; padding }

    fn from_remote(ctx: &Ctx, addr: usize) -> Option<Self> {
        // A null pointer is an unset FText, not a failed read.
        Some(Self {
            data: ctx.p.ptr(addr).unwrap_or(0),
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
    pub fn asset_fname(&self) -> FName {
        self.asset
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

/// TWeakObjectPtr<T>: { int32 ObjectIndex; int32 ObjectSerialNumber }
pub struct WeakPtr<T> {
    index: u32,
    serial: u32,
    _marker: PhantomData<T>,
}

// Manual impls so T needn't be Clone/Copy/Debug.
impl<T> Clone for WeakPtr<T> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<T> Copy for WeakPtr<T> {}
impl<T> std::fmt::Debug for WeakPtr<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "WeakPtr({}, {})", self.index, self.serial)
    }
}
impl<T> PartialEq for WeakPtr<T> {
    fn eq(&self, o: &Self) -> bool {
        self.index == o.index && self.serial == o.serial
    }
}
impl<T> Eq for WeakPtr<T> {}

impl<T> FromRemote for WeakPtr<T> {
    const REMOTE_SIZE: usize = 8;

    fn from_remote(ctx: &Ctx, addr: usize) -> Option<Self> {
        let b = ctx.p.read::<8>(addr)?;
        Some(Self {
            index: u32::from_le_bytes(b[0..4].try_into().unwrap()),
            serial: u32::from_le_bytes(b[4..8].try_into().unwrap()),
            _marker: PhantomData,
        })
    }
}

impl<T> WeakPtr<T> {
    /// A never-assigned weak pointer is all zeroes (a valid state, not an error).
    pub fn is_null(&self) -> bool {
        self.index == 0 && self.serial == 0
    }

    /// Address of the live object, or None if null, the slot was reused (stale), or the read failed.
    pub fn object_addr(&self, ctx: &Ctx) -> Option<usize> {
        if self.is_null() {
            return None;
        }
        ctx.p.gobject_by_index(ctx.base, self.index, self.serial)
    }

    pub fn is_valid(&self, ctx: &Ctx) -> bool {
        self.object_addr(ctx).is_some()
    }

    pub fn name(&self, ctx: &Ctx) -> Option<String> {
        FName::from_remote(ctx, self.object_addr(ctx)? + OFF_UOBJECT_NAME)?.resolve(ctx)
    }

    pub fn class_name(&self, ctx: &Ctx) -> Option<String> {
        let cls = ctx.p.ptr(self.object_addr(ctx)? + OFF_UOBJECT_CLASS)?;
        FName::from_remote(ctx, cls + OFF_UOBJECT_NAME)?.resolve(ctx)
    }

    pub fn outer_chain(&self, ctx: &Ctx) -> Vec<String> {
        // same loop as UObject::outer_chain, starting from the resolved address
        let mut out = Vec::new();
        let mut cur = self.object_addr(ctx);
        for _ in 0..8 {
            let Some(a) = cur else { break };
            if let Some(n) =
                FName::from_remote(ctx, a + OFF_UOBJECT_NAME).and_then(|f| f.resolve(ctx))
            {
                out.push(n);
            }
            cur = ctx.p.ptr(a + OFF_UOBJECT_OUTER);
        }
        out
    }
}

impl<T: FromRemote> WeakPtr<T> {
    /// Decode the live object as T.
    pub fn get(&self, ctx: &Ctx) -> Option<T> {
        T::from_remote(ctx, self.object_addr(ctx)?)
    }
}

pub const OFF_UOBJECT_CLASS: usize = 0x10;
pub const OFF_UOBJECT_NAME: usize = 0x18;
pub const OFF_UOBJECT_OUTER: usize = 0x20;

pub trait UObject {
    fn addr(&self) -> usize;

    fn fname(&self, ctx: &Ctx) -> Option<FName> {
        FName::from_remote(ctx, self.addr() + OFF_UOBJECT_NAME)
    }
    fn name(&self, ctx: &Ctx) -> Option<String> {
        self.fname(ctx)?.resolve(ctx)
    }
    fn class_addr(&self, ctx: &Ctx) -> Option<usize> {
        ctx.p.ptr(self.addr() + OFF_UOBJECT_CLASS)
    }
    fn class_name(&self, ctx: &Ctx) -> Option<String> {
        FName::from_remote(ctx, self.class_addr(ctx)? + OFF_UOBJECT_NAME)?.resolve(ctx)
    }
    fn outer_addr(&self, ctx: &Ctx) -> Option<usize> {
        ctx.p.ptr(self.addr() + OFF_UOBJECT_OUTER)
    }
    /// This object's name, then each outer's, e.g. ["ValeriaWaterBody", "BP_WaterBody_Lake_C_...", "PersistentLevel", ...]
    fn outer_chain(&self, ctx: &Ctx) -> Vec<String> {
        let mut out = Vec::new();
        let mut cur = Some(self.addr());
        for _ in 0..8 {
            let Some(a) = cur else { break };
            if let Some(n) =
                FName::from_remote(ctx, a + OFF_UOBJECT_NAME).and_then(|f| f.resolve(ctx))
            {
                out.push(n);
            }
            cur = ctx.p.ptr(a + OFF_UOBJECT_OUTER);
        }
        out
    }
    /// Class default objects (templates) are named "Default__<Class>".
    fn is_default_object(&self, ctx: &Ctx) -> bool {
        self.name(ctx).is_some_and(|n| n.starts_with("Default__"))
    }
}

#[macro_export]
macro_rules! uobject {
    ($($t:ty),+ $(,)?) => {$(
        impl $crate::remote::UObject for $t {
            fn addr(&self) -> usize { self.remote_addr }
        }
    )+};
}
