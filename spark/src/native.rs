use std::hash::{Hash, Hasher};

use parse::expr::{BinaryOperator, UnaryOperator};

use crate::{expr::{BinaryOperation, UnaryOperation}, ty::{LanternType, TypeId}};

macro_rules! define_native_funs {
    (for $tcx:pat, $(#[$meta:meta])* $vis:vis enum $ident:ident {
        $(
        $variant:ident = $([$base_pat:pat = $base:expr])? $name:literal ($($pat:pat = $ty:expr),* $(,)?) -> $ret_pat:pat $( = $ret:expr )?,
        )*
    }) => {
        $(#[$meta])*
        $vis enum $ident {$(
            $variant,
        )*}

        impl $ident {
            #[allow(unused)]
            pub fn from_def<'t>(
                base: Option<TypeId<'t>>,
                name: &str,
                args: &[TypeId<'t>],
                ret: TypeId<'t>,
                tcx: &$crate::ty::TypeContext<'t>,
            ) -> Result<Self, FromDefError> {
                let $tcx = tcx;
                match (base.as_deref(), name) {
                    $(
                        (base, $name) $( if let Some($base_pat) = base && $base )? => {
                            let mut args_iter = args.iter().copied();
                            $(
                                match args_iter.next().as_deref() {
                                    Some($pat) if $ty => {}
                                    _ => return Err(FromDefError::MismatchedArgs),
                                }
                            )*
                            if args_iter.next().is_some() {
                                return Err(FromDefError::MismatchedArgs);
                            }
                            match &*ret {
                                $ret_pat $(if $ret)? => {}
                                _ => return Err(FromDefError::MismatchedRet),
                            }
                            Ok(Self::$variant)
                        }
                    )*
                    _ => Err(FromDefError::NotFound),
                }
            }
        }
    };
}

define_native_funs! { for tcx,
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum NativeFun {
        Write = "write"(ty = ty.is_native(&STR_NATIVE)) -> LanternType::None,
        Flush = "flush"() -> LanternType::None,
        Gc = "gc"() -> LanternType::None,
        FloatToStr = [ty = ty.is_native(&FLOAT_NATIVE)]"to_str"(ty = ty.is_native(&FLOAT_NATIVE))
            -> ty = ty.is_native(&STR_NATIVE),
        FloatFromStr = [ty = ty.is_native(&FLOAT_NATIVE)]"from_str"(ty = ty.is_native(&STR_NATIVE))
            -> LanternType::Optional(ty) = ty.is_native(&FLOAT_NATIVE),
        FloatAsInt = [ty = ty.is_native(&FLOAT_NATIVE)]"as_int"(ty = ty.is_native(&FLOAT_NATIVE))
            -> ty = ty.is_native(&INT_NATIVE),
        IntToStr = [ty = ty.is_native(&INT_NATIVE)]"to_str"(ty = ty.is_native(&INT_NATIVE))
            -> ty = ty.is_native(&STR_NATIVE),
        IntFromStr = [ty = ty.is_native(&INT_NATIVE)]"from_str"(ty = ty.is_native(&STR_NATIVE))
            -> LanternType::Optional(ty) = ty.is_native(&INT_NATIVE),
        IntAsFloat = [ty = ty.is_native(&INT_NATIVE)]"as_float"(ty = ty.is_native(&INT_NATIVE))
            -> ty = ty.is_native(&FLOAT_NATIVE),
        Input = "input"() -> ty = ty.is_native(&STR_NATIVE),
        Concat = [ty = ty.is_native(&STR_NATIVE)]"concat"(
            ty = ty.is_native(&STR_NATIVE),
            ty = ty.is_native(&STR_NATIVE),
        ) -> ty = ty.is_native(&STR_NATIVE),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FromDefError {
    NotFound,
    MismatchedArgs,
    MismatchedRet,
}

#[derive(Debug, Clone, Copy)]
pub struct NativeType {
    pub id: usize,
    pub name: &'static str,
    pub repr: NativeRepr,
    pub ops: PrimitiveOps,
}

impl Hash for NativeType {
    fn hash<H: Hasher>(&self, state: &mut H) {
        state.write_usize(self.id);
    }
}

impl PartialEq for NativeType {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}

impl Eq for NativeType { }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NativeRepr {
    Value {
        size: usize,
        align: usize,
    },
    Ref,
}

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
pub struct PrimitiveOps {
    pub negate_op: Option<UnaryOperation>,
    pub not_op: Option<UnaryOperation>,
    pub add_op: Option<BinaryOperation>,
    pub sub_op: Option<BinaryOperation>,
    pub mult_op: Option<BinaryOperation>,
    pub div_op: Option<BinaryOperation>,
    pub mod_op: Option<BinaryOperation>,
    pub lt_op: Option<BinaryOperation>,
    pub le_op: Option<BinaryOperation>,
    pub ge_op: Option<BinaryOperation>,
    pub gt_op: Option<BinaryOperation>,
    pub eq_op: Option<BinaryOperation>,
    pub neq_op: Option<BinaryOperation>,
}

impl PrimitiveOps {
    pub fn new() -> Self {
        Self::default()
    }

    pub const fn none() -> Self {
        Self {
            negate_op: None,
            not_op: None,
            add_op: None,
            sub_op: None,
            mult_op: None,
            div_op: None,
            mod_op: None,
            lt_op: None,
            le_op: None,
            ge_op: None,
            gt_op: None,
            eq_op: None,
            neq_op: None,
        }
    }

    pub fn get_bin_op(&self, op: BinaryOperator) -> Option<BinaryOperation> {
        match op {
            BinaryOperator::Add(_) | BinaryOperator::AddAssign(_) => self.add_op,
            BinaryOperator::Sub(_) | BinaryOperator::SubAssign(_) => self.sub_op,
            BinaryOperator::Mult(_) | BinaryOperator::MultAssign(_) => self.mult_op,
            BinaryOperator::Div(_) | BinaryOperator::DivAssign(_) => self.div_op,
            BinaryOperator::Mod(_) | BinaryOperator::ModAssign(_) => self.mod_op,
            BinaryOperator::Lt(_) => self.lt_op,
            BinaryOperator::Le(_) => self.le_op,
            BinaryOperator::Gt(_) => self.gt_op,
            BinaryOperator::Ge(_) => self.ge_op,
            BinaryOperator::Eq(_) => self.eq_op,
            BinaryOperator::Neq(_) => self.neq_op,
            _ => None,
        }
    }

    pub fn get_un_op(&self, op: UnaryOperator) -> Option<UnaryOperation> {
        match op {
            UnaryOperator::Not(_) => self.not_op,
            UnaryOperator::Negate(_) => self.negate_op,
        }
    }
}

pub static BYTE_NATIVE: NativeType = NativeType {
    name: "byte",
    id: 0,
    repr: NativeRepr::Value { size: 1, align: 1 },
    ops: PrimitiveOps {
        not_op: None,
        negate_op: Some(UnaryOperation::Negi),
        add_op: Some(BinaryOperation::Addi),
        sub_op: Some(BinaryOperation::Subi),
        mult_op: Some(BinaryOperation::Multi),
        div_op: Some(BinaryOperation::Divi),
        mod_op: Some(BinaryOperation::Modi),
        lt_op: Some(BinaryOperation::ICompareLt),
        le_op: Some(BinaryOperation::ICompareLe),
        gt_op: Some(BinaryOperation::ICompareGt),
        ge_op: Some(BinaryOperation::ICompareGe),
        eq_op: Some(BinaryOperation::ICompareEq),
        neq_op: Some(BinaryOperation::ICompareNeq),
    },
};
pub static INT_NATIVE: NativeType = NativeType {
    name: "int",
    id: 1,
    repr: NativeRepr::Value { size: 8, align: 8 },
    ops: PrimitiveOps {
        not_op: None,
        negate_op: Some(UnaryOperation::Negi),
        add_op: Some(BinaryOperation::Addi),
        sub_op: Some(BinaryOperation::Subi),
        mult_op: Some(BinaryOperation::Multi),
        div_op: Some(BinaryOperation::Divi),
        mod_op: Some(BinaryOperation::Modi),
        lt_op: Some(BinaryOperation::ICompareLt),
        le_op: Some(BinaryOperation::ICompareLe),
        gt_op: Some(BinaryOperation::ICompareGt),
        ge_op: Some(BinaryOperation::ICompareGe),
        eq_op: Some(BinaryOperation::ICompareEq),
        neq_op: Some(BinaryOperation::ICompareNeq),
    },
};
pub static FLOAT_NATIVE: NativeType = NativeType {
    name: "float",
    id: 2,
    repr: NativeRepr::Value { size: 8, align: 8 },
    ops: PrimitiveOps {
        not_op: None,
        negate_op: Some(UnaryOperation::Negf),
        add_op: Some(BinaryOperation::Addf),
        sub_op: Some(BinaryOperation::Subf),
        mult_op: Some(BinaryOperation::Multf),
        div_op: Some(BinaryOperation::Divf),
        mod_op: Some(BinaryOperation::Modf),
        lt_op: Some(BinaryOperation::FCompareLt),
        le_op: Some(BinaryOperation::FCompareLe),
        gt_op: Some(BinaryOperation::FCompareGt),
        ge_op: Some(BinaryOperation::FCompareGe),
        eq_op: Some(BinaryOperation::FCompareEq),
        neq_op: Some(BinaryOperation::FCompareNeq),
    },
};
pub static BOOL_NATIVE: NativeType = NativeType {
    name: "bool",
    id: 3,
    repr: NativeRepr::Value { size: 1, align: 1 },
    ops: PrimitiveOps {
        not_op: Some(UnaryOperation::Not),
        eq_op: Some(BinaryOperation::ICompareEq),
        neq_op: Some(BinaryOperation::ICompareNeq),
        ..PrimitiveOps::none()
    },
};
pub static STR_NATIVE: NativeType = NativeType {
    name: "str",
    id: 4,
    repr: NativeRepr::Ref,
    ops: PrimitiveOps::none(),
};

pub fn get_native(name: &str) -> Option<&'static NativeType> {
    match name {
        "byte" => Some(&BYTE_NATIVE),
        "int" => Some(&INT_NATIVE),
        "float" => Some(&FLOAT_NATIVE),
        "bool" => Some(&BOOL_NATIVE),
        "str" => Some(&STR_NATIVE),
        _ => None,
    }
}

