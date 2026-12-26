use std::{cell::{OnceCell, RefCell}, collections::HashSet, hash::{Hash, Hasher}, ops::Deref, ptr};

use arena::Arena;
use diagnostic::{Diagnostic, error, symbol::{Symbol, SymbolDisplay, SymbolTable}};
use parse::{FunType, Type, Visibility};

use crate::{def::{LanternStructData, LanternStructField}, native::{NativeRepr, NativeType}, scope::Scope};

#[derive(Debug, Clone, Copy)]
pub struct TypeId<'t>(&'t LanternType<'t>);

impl PartialEq for TypeId<'_> {
    fn eq(&self, other: &Self) -> bool {
        // avoid stack overflows with recursive data types
        ptr::eq(self.0, other.0)
    }
}

impl<'t> PartialEq<&'_ LanternType<'t>> for TypeId<'t> {
    fn eq(&self, other: &&'_ LanternType<'t>) -> bool {
        ptr::eq(self.0, *other)
    }
}

impl Eq for TypeId<'_> { }

impl Hash for TypeId<'_> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        state.write_usize(ptr::from_ref(self.0).addr());
    }
}

impl<'t> TypeId<'t> {
    pub fn as_ty(&self) -> &'t LanternType<'t> {
        self.0
    }

    pub fn is_applicable(self, other: Self) -> bool {
        match (&*self, &*other) {
            (LanternType::Error, _)
            | (_, LanternType::Error)
            | (LanternType::None, LanternType::Optional(_)) => true,
            (ty, LanternType::Optional(inner)) if *inner == ty => true,
            (l, r) => l == r,
        }
    }
}

impl SymbolDisplay for TypeId<'_> {
    fn display(&self, symbol_table: &SymbolTable) -> String {
        self.0.display(symbol_table)
    }
}

impl<'t> Deref for TypeId<'t> {
    type Target = LanternType<'t>;

    fn deref(&self) -> &Self::Target {
        self.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum LanternType<'t> {
    Struct(StructType<'t>),
    Native(&'static NativeType),
    Array(TypeId<'t>),
    Function {
        args: Vec<TypeId<'t>>,
        ret: TypeId<'t>,
    },
    Optional(TypeId<'t>),
    None,
    Error,
}

impl SymbolDisplay for LanternType<'_> {
    fn display(&self, symbol_table: &SymbolTable) -> String {
        match self {
            Self::Struct(StructType { name, .. }) => name.display(symbol_table),
            Self::Native(NativeType { name, .. }) => name.to_string(),
            Self::Array(id) => format!("[{}]", id.display(symbol_table)),
            Self::Function { args, ret, .. } => {
                format!("fun({}) -> {}", args.iter().map(|ty| ty.display(symbol_table)).collect::<Vec<_>>().join(", "), ret.display(symbol_table))
            }
            Self::Optional(ty) => format!("?{}", ty.display(symbol_table)),
            Self::None => "none".to_string(),
            Self::Error => "<error>".to_string(),
        }
    }
}

impl<'t> LanternType<'t> {
    pub fn resolve(ty: &Type, scope: &Scope<'_, 't>, tcx: &TypeContext<'t>) -> Result<TypeId<'t>, Diagnostic> {
        let ty = match ty {
            Type::Optional(_, ty) => {
                let inner = Self::resolve(ty, scope, tcx)?;
                if matches!(*inner, LanternType::Optional(_)) {
                    return Err(error!(ty.span() => "optionals cannot be nested"));
                }
                Self::Optional(inner)
            }
            Type::Array(_, inner, _) => {
                let inner = Self::resolve(inner, scope, tcx)?;
                if inner.needs_tag() {
                    return Err(error!(ty.span() => "optional primitives are currently not supported as array elements"))
                }
                Self::Array(inner)
            },
            Type::Fun(FunType { args, ret, .. }) => {
                let args = args.iter().map(|r#type| Self::resolve(r#type, scope, tcx)).collect::<Result<_, _>>()?;
                let ret = ret.as_ref()
                    .map(|(_, r#type)| Self::resolve(r#type, scope, tcx))
                    .unwrap_or(Ok(tcx.none()))?;
                Self::Function { args, ret }
            }
            Type::Path(path) => {
                if path.items.len() > 1 {
                    // module.Type
                    return Err(error!(path.span() => "named imports are not supported yet"))
                }
                return scope.item(path.last().0).ok_or(error!(path.span() => "unknown type"));
            }
        };
        Ok(tcx.intern(ty))
    }

    pub fn is_primitive(&self) -> bool {
        matches!(self, Self::Native(NativeType { repr: NativeRepr::Value { .. }, .. }) | Self::Function { .. })
    }

    pub fn is_ref(&self) -> bool {
        match self {
            Self::Struct(_) | Self::Array(..) | Self::Native(NativeType { repr: NativeRepr::Ref, .. }) => true,
            Self::Optional(inner) => inner.is_ref(),
            _ => false,
        }
    }

    pub fn needs_tag(&self) -> bool {
        matches!(self, Self::Optional(inner) if !inner.is_ref())
    }

    pub fn is_native(&self, native: &'static NativeType) -> bool {
        *self == Self::Error || *self == LanternType::Native(native)
    }

    pub fn is_array(&self, inner: TypeId<'t>) -> bool {
        matches!(self, Self::Array(self_inner) if *self_inner == inner)
    }

    pub fn size(&self) -> usize {
        match self {
            Self::Struct(_) => 8,
            Self::Native(NativeType { repr: NativeRepr::Value { size, .. }, .. }) => *size,
            Self::Native(_) => 8,
            Self::Array(..) => 8,
            Self::Function { .. } => 8,
            Self::Optional(ty) => ty.size(),
            // none is a ptr
            Self::None => 8,
            Self::Error => 8,
        }
    }

    pub fn alignment(&self) -> usize {
        match self {
            Self::Struct(_) => 8,
            Self::Native(NativeType { repr: NativeRepr::Value { align, .. }, .. }) => *align,
            Self::Native(_) => 8,
            Self::Array(..) => 8,
            Self::Function { .. } => 8,
            Self::Optional(ty) => ty.alignment(),
            // none is a ptr
            Self::None => 8,
            Self::Error => 8,
        }
    }
}

#[derive(Debug, Clone)]
pub struct StructType<'t> {
    pub id: usize,
    pub name: Symbol,
    pub data: OnceCell<LanternStructData<'t>>,
}

impl Hash for StructType<'_> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        state.write_usize(self.id);
    }
}

impl PartialEq for StructType<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}

impl Eq for StructType<'_> { }

impl<'t> StructType<'t> {
    pub fn new(id: usize, name: Symbol) -> Self {
        Self {
            id,
            name,
            data: OnceCell::new(),
        }
    }

    pub fn init(&self, fields: Box<[(Visibility, Symbol, TypeId<'t>)]>) {
        if self.data.set(LanternStructData::new(fields)).is_err() {
            panic!("double-init on lantern struct")
        }
    }

    pub fn data(&self) -> &LanternStructData<'t> {
        match self.data.get() {
            Some(data) => data,
            None => panic!("struct data not initialized"),
        }
    }

    pub fn find_field(&self, name: Symbol) -> Option<LanternStructField<'t>> {
        self.data().find_field(name)
    }
}

#[derive(Debug)]
pub struct TypeContext<'t> {
    arena: &'t Arena<LanternType<'t>>,
    lookup: RefCell<HashSet<&'t LanternType<'t>>>,
    builtins: RefCell<[Option<TypeId<'t>>; BuiltinType::SIZE]>,
}

impl<'t> TypeContext<'t> {
    pub fn new(arena: &'t Arena<LanternType<'t>>) -> Self {
        Self {
            arena,
            lookup: RefCell::new(HashSet::new()),
            builtins: RefCell::new([None; BuiltinType::SIZE]),
        }
    }

    pub fn error(&self) -> TypeId<'t> {
        self.intern(LanternType::Error)
    }

    pub fn none(&self) -> TypeId<'t> {
        self.intern(LanternType::None)
    }

    pub fn native(&self, native: &'static NativeType) -> TypeId<'t> {
        self.intern(LanternType::Native(native))
    }

    pub fn builtin(&self, builtin: BuiltinType) -> TypeId<'t> {
        let builtins = self.builtins.borrow();
        match builtins[builtin as usize] {
            Some(ty) => ty,
            None => panic!("builtin {builtin:?} has not been interned"),
        }
    }

    pub fn into_builtins(self, offset: usize) -> [usize; BuiltinType::SIZE] {
        let builtins = self.builtins.into_inner();
        let mut ids = [0; BuiltinType::SIZE];
        for (i, ty) in builtins.iter().enumerate() {
            let id = match *ty.expect("builtin has been interned") {
                LanternType::Struct(StructType { id, .. }) => id + offset,
                _ => panic!("expected builtin to be a struct"),
            };
            ids[i] = id;
        }
        ids
    }

    #[must_use]
    pub fn link_builtin(&self, builtin: BuiltinType, id: TypeId<'t>) -> bool {
        let mut builtins = self.builtins.borrow_mut();
        match &mut builtins[builtin as usize] {
            ty @ None => {
                *ty = Some(id);
                true
            }
            Some(_) => false,
        }
    }

    pub fn intern(&self, ty: LanternType<'t>) -> TypeId<'t> {
        let mut lookup = self.lookup.borrow_mut();
        if let Some(id) = lookup.get(&ty) {
            TypeId(id)
        } else {
            let ty = self.arena.allocate(ty);
            lookup.insert(ty);
            TypeId(ty)
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BuiltinType { }

impl BuiltinType {
    pub const SIZE: usize = 0;
}

