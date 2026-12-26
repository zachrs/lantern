use diagnostic::{FileId, symbol::Symbol};
use parse::{Visibility};

use crate::{native::NativeType, ty::{LanternType, TypeContext, TypeId}};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LanternVariable<'t> {
    pub index: usize,
    pub ty: TypeId<'t>,
}

impl<'t> LanternVariable<'t> {
    pub fn new(index: usize, ty: TypeId<'t>) -> Self {
        Self { index, ty }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LanternFunction<'t> {
    pub source: FileId,
    pub vis: Visibility,
    pub index: usize,
    pub args: Vec<(Symbol, TypeId<'t>)>,
    pub ret: TypeId<'t>,
    pub ty: TypeId<'t>,
}

impl<'t> LanternFunction<'t> {
    pub fn new(source: FileId, vis: Visibility, index: usize, args: Vec<(Symbol, TypeId<'t>)>, ret: TypeId<'t>, tcx: &TypeContext<'t>) -> Self {
        Self {
            vis,
            source,
            ty: tcx.intern(Self::to_assoc_type(&args, ret)),
            index,
            args,
            ret,
        }
    }

    pub fn has_receiver(&self, recv: TypeId<'t>) -> bool {
        self.args.first().is_some_and(|(_, ty)| *ty == recv)
    }

    fn to_assoc_type(args: &[(Symbol, TypeId<'t>)], ret: TypeId<'t>) -> LanternType<'t> {
        LanternType::Function { args: args.iter().map(|(_, ty)| *ty).collect(), ret }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TypeDef<'t> {
    pub source: FileId,
    pub vis: Visibility,
    pub ty: TypeId<'t>,
}

impl<'t> TypeDef<'t> {
    pub fn new(source: FileId, vis: Visibility, ty: TypeId<'t>) -> Self {
        Self {
            source,
            vis,
            ty,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LanternStructData<'t> {
    fields: Box<[LanternStructField<'t>]>,
    size: usize,
}

impl<'t> LanternStructData<'t> {
    pub fn new(fields: Box<[(Visibility, Symbol, TypeId<'t>)]>) -> Self {
        let alignment = fields.iter()
            .map(|(_, _, ty)| ty.alignment())
            .max()
            .unwrap_or(1);

        let mut size = 0usize;
        let fields = fields.into_iter()
            .map(|(vis, name, ty)| {
                size = size.next_multiple_of(ty.alignment());
                let field = LanternStructField { vis, name, offset: size, ty };
                size += ty.size();
                field
            })
            .collect();
        size = size.next_multiple_of(alignment);

        Self {
            fields,
            size,
        }
    }

    pub fn size(&self) -> usize {
        self.size
    }

    pub fn fields(&self) -> &[LanternStructField<'t>] {
        &self.fields
    }

    pub fn find_field(&self, name: Symbol) -> Option<LanternStructField<'t>> {
        self.fields.iter().find(|field| field.name == name).copied()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LanternStructField<'t> {
    pub vis: Visibility,
    pub name: Symbol,
    pub offset: usize,
    pub ty: TypeId<'t>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LanternNative {
    pub source: FileId,
    pub vis: Visibility,
    pub name: Symbol,
    pub ty: NativeType,
}

impl LanternNative {
    pub fn new(source: FileId, vis: Visibility, name: Symbol, ty: NativeType) -> Self {
        Self {
            source,
            vis,
            name,
            ty,
        }
    }
}

