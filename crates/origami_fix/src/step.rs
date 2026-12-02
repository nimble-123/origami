//! The input of one pipeline step.

use crate::Release;
use origami_abap::block_pairs::Role;
use origami_abap::structure;
use origami_syntax::{
    Code, Diagnostic, LangOptions, Severity, SourceText, Token, TokenIndex, TokenStream, Trivia,
    TriviaPosition,
};
use std::cell::OnceCell;
use std::collections::{BTreeSet, HashSet};
use std::ops::Range;

/// The tokens, comments and statements of one ABAP source at one step of
/// the pipeline. Each step is lexed from text, so a rule sees exactly what
/// the next rule and the formatter see.
#[derive(Debug, Clone)]
pub struct Step {
    /// Normalized source text (LF line breaks, no BOM).
    pub text: String,
    pub stream: TokenStream,
    /// Token ranges of the statements, each up to and including its period
    /// (the structural pass, `origami_abap::structure`).
    pub statements: Vec<Range<usize>>,
    /// The configured `abap_release`, the same in every step of a run; `None`
    /// when it is not set.
    pub release: Option<Release>,
    /// Indices into `stream.trivia` of the comments. Their anchors ascend,
    /// which those of all trivia do not (whitespace before an end-of-line
    /// comment leads the next token).
    comments: Vec<usize>,
    /// For each statement, its role in a block (the structural pass), and
    /// for an opener or closer the statement it pairs with.
    roles: Vec<Option<Role>>,
    pairs: Vec<Option<usize>>,
    /// What `format` makes of the text, read the first time a warning rule
    /// asks (the two warning rules of a run share it).
    recognition: OnceCell<Recognition>,
}

/// Which statements `format` recognizes, with the default options
/// (docs/REWRITES.md, "Warnings without a change", condition 2 of
/// "analysable").
#[derive(Debug, Clone)]
pub(crate) struct Recognition {
    /// `format` reports W004 for the file, or fails: no statement counts as
    /// recognized.
    pub nothing: bool,
    /// The start offsets of the first tokens of the statements `format`
    /// reports W003 for.
    pub unrecognized: HashSet<u32>,
}

impl Step {
    /// Lexes `text` and runs the structural pass; an error there is E001 to
    /// E004. The step has no release.
    pub fn new(text: String) -> Result<Step, Diagnostic> {
        let stream = origami_abap::lex(&SourceText::from_normalized(text.as_str()))?;
        let (statements, roles): (Vec<_>, Vec<_>) = structure::check(&text, &stream)?
            .into_iter()
            .map(|s| (s.tokens, s.role))
            .unzip();
        // The structural pass accepted the pairs, so a stack of the open
        // openers finds them.
        let mut pairs = vec![None; roles.len()];
        let mut open = Vec::new();
        for (s, role) in roles.iter().enumerate() {
            match role {
                Some(Role::Opener(_)) => open.push(s),
                Some(Role::Closer) => {
                    if let Some(o) = open.pop() {
                        (pairs[o], pairs[s]) = (Some(s), Some(o));
                    }
                }
                _ => {}
            }
        }
        let comments = (0..stream.trivia.len())
            .filter(|&k| stream.trivia[k].is_comment())
            .collect();
        Ok(Step {
            text,
            stream,
            statements,
            release: None,
            comments,
            roles,
            pairs,
            recognition: OnceCell::new(),
        })
    }

    /// Which statements `format` recognizes in this text; computed once.
    pub(crate) fn recognition(&self) -> &Recognition {
        self.recognition.get_or_init(|| {
            let none = BTreeSet::new();
            let r = origami_abap::format(
                &SourceText::from_normalized(self.text.as_str()),
                &LangOptions::default(),
                &none,
                &none,
                false,
            );
            Recognition {
                nothing: r
                    .diagnostics
                    .iter()
                    .any(|d| d.severity() >= Severity::Error || d.code == Code::W004),
                unrecognized: r
                    .diagnostics
                    .iter()
                    .filter(|d| d.code == Code::W003)
                    .map(|d| d.start)
                    .collect(),
            }
        })
    }

    pub fn tokens(&self) -> &[Token] {
        &self.stream.tokens
    }

    pub fn token(&self, i: TokenIndex) -> &Token {
        &self.stream.tokens[i.0 as usize]
    }

    pub fn token_text(&self, i: TokenIndex) -> &str {
        self.token(i).text(&self.text)
    }

    /// The statement that contains token `i`.
    pub fn statement_of(&self, i: TokenIndex) -> Option<usize> {
        let i = i.0 as usize;
        let k = self.statements.partition_point(|s| s.end <= i);
        self.statements.get(k).filter(|s| s.contains(&i)).map(|_| k)
    }

    /// Whether statement `s` opens or closes a block (docs/REWRITES.md,
    /// "Terms", "Blocks"): `IF`, `ENDIF`, `METHOD`, `CLASS … DEFINITION`
    /// and so on, as the structural pass pairs them; not `ELSE`, `WHEN` or
    /// the visibility sections.
    pub fn opens_or_closes_block(&self, s: usize) -> bool {
        matches!(self.roles[s], Some(Role::Opener(_) | Role::Closer))
    }

    /// The role of statement `s` in a block: an opener with the word of its
    /// closer, an intermediate (`ELSE`, `WHEN`, a visibility section) or a
    /// closer; `None` for any other statement.
    pub fn block_role(&self, s: usize) -> Option<Role> {
        self.roles[s]
    }

    /// For an opener the closer the structural pass pairs it with, for a
    /// closer its opener.
    pub fn block_pair(&self, s: usize) -> Option<usize> {
        self.pairs[s]
    }

    /// The comments attached to token `i` in `position`, in source order.
    /// `i` may be the end-of-file anchor.
    pub fn comments(
        &self,
        i: TokenIndex,
        position: TriviaPosition,
    ) -> impl Iterator<Item = &Trivia> + '_ {
        let trivia = &self.stream.trivia;
        let from = self.comments.partition_point(|&k| trivia[k].anchor < i);
        self.comments[from..]
            .iter()
            .map(move |&k| &trivia[k])
            .take_while(move |c| c.anchor == i)
            .filter(move |c| c.position == position)
    }
}
