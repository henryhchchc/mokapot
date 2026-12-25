use std::fmt;

pub(crate) fn debug_list<I>(items: I) -> impl FnOnce(&mut fmt::Formatter<'_>) -> fmt::Result
where
    I: IntoIterator,
    I::Item: fmt::Debug,
{
    move |f| f.debug_list().entries(items).finish()
}
