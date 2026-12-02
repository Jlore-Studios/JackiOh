//! Stinkyscape #4.2 KY's Last Exam's bank of impossible problems (SPEC §8.10 row S 4.2, R420, R465,
//! R1870002). Changing a problem is a patch. Four options; the match RNG draws the answer and the
//! letters' order (R465).

pub const KY_LAST_EXAM_OPTIONS: usize = 4;

pub struct ImpossibleProblem {
    pub id: &'static str,
    pub statement: &'static str,
    pub options: [&'static str; KY_LAST_EXAM_OPTIONS],
}

pub const KY_LAST_EXAM_BANK: &[ImpossibleProblem] = &[
    ImpossibleProblem {
        id: "x1",
        statement: "x = ?",
        options: ["1", "2", "3", "4"],
    },
    ImpossibleProblem {
        id: "x2",
        statement: "x + y = ?",
        options: ["0", "1", "2", "3"],
    },
    ImpossibleProblem {
        id: "x3",
        statement: "f(1) = ?",
        options: ["0", "1", "2", "−1"],
    },
    ImpossibleProblem {
        id: "x4",
        statement: "n mod 4 = ?",
        options: ["0", "1", "2", "3"],
    },
    ImpossibleProblem {
        id: "x5",
        statement: "∫₀¹ f(x) dx = ?",
        options: ["0", "1/2", "1", "2"],
    },
    ImpossibleProblem {
        id: "x6",
        statement: "BB(6) mod 4 = ?",
        options: ["0", "1", "2", "3"],
    },
    ImpossibleProblem {
        id: "x7",
        statement: "a₁₀₀ = ?",
        options: ["0", "1", "99", "100"],
    },
    ImpossibleProblem {
        id: "x8",
        statement: "lim (n→∞) aₙ = ?",
        options: ["0", "1", "−1", "∞"],
    },
];
