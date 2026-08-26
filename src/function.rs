//! Callable objects.
//!
//! pampy treats callables three different ways:
//!   * as a **pattern** - `callable(pattern)` -> `pattern(value)` must return
//!     `bool` or `(bool, list)`;
//!   * as an **action** - `run()` splats the extracted arguments into it and
//!     converts a `TypeError` into a `MatchError` carrying the lambda source;
//!   * as a **value** - `Callable[[int], float]` introspects the annotations
//!     via `inspect.getfullargspec`.
//!
//! `PyFunc` therefore carries the argument spec, the annotations and the
//! source text, in addition to the body.

use std::rc::Rc;

use crate::error::{Error, Result};
use crate::value::Value;

/// One entry of `inspect.getfullargspec(f).args`, with its annotation/default.
#[derive(Clone)]
pub struct Param {
    pub name: String,
    /// `f.__annotations__[name]`, if the parameter is annotated.
    pub annotation: Option<Value>,
    /// The default value, if the parameter has one.
    pub default: Option<Value>,
}

impl Param {
    pub fn new(name: &str) -> Param {
        Param {
            name: name.to_string(),
            annotation: None,
            default: None,
        }
    }

    pub fn annotated(name: &str, annotation: Value) -> Param {
        Param {
            name: name.to_string(),
            annotation: Some(annotation),
            default: None,
        }
    }

    pub fn with_default(mut self, default: Value) -> Param {
        self.default = Some(default);
        self
    }
}

type Body = dyn Fn(&[Value]) -> Result<Value>;

/// A Python function / lambda.
pub struct PyFunc {
    /// `f.__name__`; `"<lambda>"` for lambdas.
    pub name: String,
    /// `inspect.getfullargspec(f).args`
    pub params: Vec<Param>,
    /// Whether the signature ends with `*args`.
    pub varargs: bool,
    /// `f.__annotations__['return']`
    pub returns: Option<Value>,
    /// `inspect.getsource(f)`. `None` reproduces the `OSError` branch of
    /// `get_lambda_args_error_msg`.
    pub source: Option<String>,
    body: Box<Body>,
}

impl PyFunc {
    /// `def <name>(<params>) -> <returns>: <body>`
    pub fn new<F>(name: &str, params: Vec<Param>, body: F) -> Rc<PyFunc>
    where
        F: Fn(&[Value]) -> Result<Value> + 'static,
    {
        Rc::new(PyFunc {
            name: name.to_string(),
            params,
            varargs: false,
            returns: None,
            source: None,
            body: Box::new(body),
        })
    }

    /// `lambda <arity args>: <body>`; `source` is what `inspect.getsource`
    /// would return, and is reported when the argument count does not match.
    pub fn lambda<F>(source: &str, arity: usize, body: F) -> Rc<PyFunc>
    where
        F: Fn(&[Value]) -> Result<Value> + 'static,
    {
        Rc::new(PyFunc {
            name: "<lambda>".to_string(),
            params: (0..arity).map(|i| Param::new(&format!("a{}", i))).collect(),
            varargs: false,
            returns: None,
            source: Some(source.to_string()),
            body: Box::new(body),
        })
    }

    /// `lambda *args: <body>`
    pub fn lambda_varargs<F>(source: &str, body: F) -> Rc<PyFunc>
    where
        F: Fn(&[Value]) -> Result<Value> + 'static,
    {
        Rc::new(PyFunc {
            name: "<lambda>".to_string(),
            params: Vec::new(),
            varargs: true,
            returns: None,
            source: Some(source.to_string()),
            body: Box::new(body),
        })
    }

    /// Attach annotations, so `Callable[[...], ...]` can match this function.
    pub fn annotated<F>(
        name: &str,
        params: Vec<Param>,
        returns: Option<Value>,
        body: F,
    ) -> Rc<PyFunc>
    where
        F: Fn(&[Value]) -> Result<Value> + 'static,
    {
        Rc::new(PyFunc {
            name: name.to_string(),
            params,
            varargs: false,
            returns,
            source: None,
            body: Box::new(body),
        })
    }

    /// Number of parameters without a default value.
    fn required(&self) -> usize {
        self.params.iter().filter(|p| p.default.is_none()).count()
    }

    /// `f(*args)` - raises `TypeError` on an argument-count mismatch, exactly
    /// like CPython does.
    pub fn call(&self, args: &[Value]) -> Result<Value> {
        let required = self.required();
        let too_few = args.len() < required;
        let too_many = !self.varargs && args.len() > self.params.len();
        if too_few || too_many {
            return Err(Error::type_error(format!(
                "{}() takes {} positional argument{} but {} {} given",
                self.name,
                self.params.len(),
                if self.params.len() == 1 { "" } else { "s" },
                args.len(),
                if args.len() == 1 { "was" } else { "were" },
            )));
        }
        // Fill in defaults for the omitted trailing parameters.
        if !self.varargs && args.len() < self.params.len() {
            let mut full: Vec<Value> = args.to_vec();
            for param in &self.params[args.len()..] {
                match &param.default {
                    Some(d) => full.push(d.clone()),
                    None => break,
                }
            }
            return (self.body)(&full);
        }
        (self.body)(args)
    }
}

impl std::fmt::Debug for PyFunc {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "<function {}>", self.name)
    }
}
