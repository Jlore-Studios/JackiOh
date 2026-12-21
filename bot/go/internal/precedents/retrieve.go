package precedents

// Finding the precedents nearest a question: TF-IDF over their words, cosine similarity, deterministic.

import (
	"math"
	"sort"
	"strings"
	"unicode"

	"github.com/Jlore-Studios/JackiOh/bot/go/internal/py"
)

// Stopwords are the words too common in questions to tell one from another.
var Stopwords = map[string]bool{}

func init() {
	for _, w := range strings.Fields(`the and for that this with from are was were but not its it's into
		than then them they their there what when which who will would can could should shall may might must
		have has had been being does did doing done only also just more most such each other any all one two
		our you your yes out about over under after before because while where how why issue issues option
		options run runs bot builder build pass change changes trade off tradeoff suggestion question
		decision person here same some these those very still once both either`) {
		Stopwords[w] = true
	}
}

// Words are the words of `text` that tell it apart: lower case, letters and digits, three or more long,
// not a stopword.
func Words(text string) []string {
	var out []string
	for _, w := range strings.FieldsFunc(py.Lower(text), func(r rune) bool {
		return !unicode.IsLetter(r) && !unicode.IsDigit(r) && r != '_'
	}) {
		if py.Len(w) >= 3 && !Stopwords[w] {
			out = append(out, w)
		}
	}
	return out
}

// Text is what a decision is retrieved by: its title, problem, question and options.
func (d *Decision) Text() string {
	parts := []string{d.Title, d.Problem, d.Question}
	for _, o := range d.Options {
		parts = append(parts, o.Change, o.Tradeoff)
	}
	return strings.Join(parts, "\n")
}

// Index is the decisions' words, weighted by how rare each is among them.
type Index struct {
	decisions []*Decision
	vectors   []map[string]float64
	idf       map[string]float64
}

func NewIndex(decisions []*Decision) *Index {
	x := &Index{decisions: decisions, idf: map[string]float64{}}
	df := map[string]int{}
	counts := make([]map[string]int, len(decisions))
	for i, d := range decisions {
		counts[i] = map[string]int{}
		for _, w := range Words(d.Text()) {
			counts[i][w]++
		}
		for w := range counts[i] {
			df[w]++
		}
	}
	n := float64(len(decisions))
	for w, k := range df {
		x.idf[w] = math.Log((1+n)/(1+float64(k))) + 1
	}
	for i := range decisions {
		x.vectors = append(x.vectors, x.vector(counts[i]))
	}
	return x
}

func (x *Index) vector(counts map[string]int) map[string]float64 {
	v := map[string]float64{}
	norm := 0.0
	words := make([]string, 0, len(counts))
	for w := range counts {
		words = append(words, w)
	}
	sort.Strings(words)
	for _, w := range words {
		k := counts[w]
		idf, ok := x.idf[w]
		if !ok {
			continue
		}
		weight := (1 + math.Log(float64(k))) * idf
		v[w] = weight
		norm += weight * weight
	}
	if norm > 0 {
		norm = math.Sqrt(norm)
		for w := range v {
			v[w] /= norm
		}
	}
	return v
}

// Scored is a decision and how near the question it is (cosine similarity, 0 to 1).
type Scored struct {
	Decision *Decision
	Score    float64
}

// Nearest is the `k` decisions nearest `text` that `keep` lets through (nil keeps all), nearest first; ties go
// to the newer. A decision with nothing in common scores 0 and is left out.
func (x *Index) Nearest(text string, k int, keep func(*Decision) bool) []Scored {
	counts := map[string]int{}
	for _, w := range Words(text) {
		counts[w]++
	}
	q := x.vector(counts)
	words := make([]string, 0, len(q))
	for w := range q {
		words = append(words, w)
	}
	sort.Strings(words) // a fixed order of sums, so ties fall the same way every time
	var out []Scored
	for i, d := range x.decisions {
		if keep != nil && !keep(d) {
			continue
		}
		score := 0.0
		for _, w := range words {
			score += q[w] * x.vectors[i][w]
		}
		if score > 0 {
			out = append(out, Scored{Decision: d, Score: score})
		}
	}
	sort.SliceStable(out, func(i, j int) bool {
		if out[i].Score != out[j].Score {
			return out[i].Score > out[j].Score
		}
		return out[i].Decision.AskedAt > out[j].Decision.AskedAt
	})
	if len(out) > k {
		out = out[:k]
	}
	return out
}
