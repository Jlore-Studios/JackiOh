// unittest.TestCase's assertions, for every file of the package: each is the Python method of
// the same name with the test first, and fails the test at once, as a Python assertion raises.
// Python's ==, `in`, bool() and `is None` are pyEqual, pyIn, pyTruthy and pyIsNone, over JSON
// values (internal/pyjson) and the Go values the ports hold Python's in (a set is a map[T]bool,
// a tuple an array or a struct, None a nil or "").
//
// Below them, one copy each of the Python builtins and idioms the files share and of
// unittest.mock's patch.
package tests

import (
	"bytes"
	"fmt"
	"io"
	"maps"
	"math"
	"os"
	"reflect"
	"regexp"
	"slices"
	"strconv"
	"strings"
	"testing"
	"time"

	"github.com/Jlore-Studios/JackiOh/bot/go/internal/herr"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/py"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/pyjson"
)

func assertEqual(t *testing.T, got, want any, msg ...any) {
	t.Helper()
	if !pyEqual(got, want) {
		t.Fatalf("assertEqual failed%s\n got: %s\nwant: %s", assertMsg(msg), show(got), show(want))
	}
}

func assertNotEqual(t *testing.T, got, other any, msg ...any) {
	t.Helper()
	if pyEqual(got, other) {
		t.Fatalf("assertNotEqual failed%s: both are %s", assertMsg(msg), show(got))
	}
}

func assertIn(t *testing.T, member, container any, msg ...any) {
	t.Helper()
	if !pyIn(member, container) {
		t.Fatalf("assertIn failed%s\n%s\nnot found in\n%s", assertMsg(msg), show(member),
			showContainer(member, container))
	}
}

func assertNotIn(t *testing.T, member, container any, msg ...any) {
	t.Helper()
	if pyIn(member, container) {
		t.Fatalf("assertNotIn failed%s\n%s\nunexpectedly found in\n%s", assertMsg(msg), show(member),
			showContainer(member, container))
	}
}

func assertTrue(t *testing.T, v any, msg ...any) {
	t.Helper()
	if !pyTruthy(v) {
		t.Fatalf("assertTrue failed%s: %s is not true", assertMsg(msg), showBool(v))
	}
}

func assertFalse(t *testing.T, v any, msg ...any) {
	t.Helper()
	if pyTruthy(v) {
		t.Fatalf("assertFalse failed%s: %s is not false", assertMsg(msg), showBool(v))
	}
}

func assertIsNone(t *testing.T, v any, msg ...any) {
	t.Helper()
	if !pyIsNone(v) {
		t.Fatalf("assertIsNone failed%s: %s is not None", assertMsg(msg), show(v))
	}
}

func assertIsNotNone(t *testing.T, v any, msg ...any) {
	t.Helper()
	if pyIsNone(v) {
		t.Fatalf("assertIsNotNone failed%s: unexpectedly None (%s)", assertMsg(msg), show(v))
	}
}

// assertAlmostEqual: equal, or their difference rounded to 7 places is 0.
func assertAlmostEqual(t *testing.T, got any, want float64, msg ...any) {
	t.Helper()
	f, ok := pyjson.AsFloat(got)
	if !ok || (f != want && py.RoundN(math.Abs(f-want), 7) != 0) {
		t.Fatalf("assertAlmostEqual failed%s: %s != %v within 7 places", assertMsg(msg), show(got), want)
	}
}

func assertLess(t *testing.T, a, b int, msg ...any) {
	t.Helper()
	if !(a < b) {
		t.Fatalf("assertLess failed%s: %d not less than %d", assertMsg(msg), a, b)
	}
}

func assertLessEqual(t *testing.T, a, b int, msg ...any) {
	t.Helper()
	if !(a <= b) {
		t.Fatalf("assertLessEqual failed%s: %d not less than or equal to %d", assertMsg(msg), a, b)
	}
}

func assertRegex(t *testing.T, text, pattern string, msg ...any) {
	t.Helper()
	if !regexp.MustCompile(pattern).MatchString(text) {
		t.Fatalf("assertRegex failed%s: Regex didn't match: %q not found in\n%s", assertMsg(msg), pattern,
			showContainer(pattern, text))
	}
}

func assertNotRegex(t *testing.T, text, pattern string, msg ...any) {
	t.Helper()
	if m := regexp.MustCompile(pattern).FindStringIndex(text); m != nil {
		t.Fatalf("assertNotRegex failed%s: Regex matched: %q matches %q in\n%s", assertMsg(msg),
			text[m[0]:m[1]], pattern, showContainer(text[m[0]:m[1]], text))
	}
}

func assertRaises[E error](t *testing.T, fn func(), msg ...any) E {
	t.Helper()
	caught, ok := herr.Catch[E](fn)
	if !ok {
		var want E
		t.Fatalf("assertRaises failed%s: %T not raised", assertMsg(msg), want)
	}
	return caught
}

// assertRaisesRegex is assertRaisesRegex(E, regex): fn raises an E whose text re.search finds
// the pattern in.
func assertRaisesRegex[E error](t *testing.T, pattern string, fn func(), msg ...any) E {
	t.Helper()
	caught := assertRaises[E](t, fn, msg...)
	if !regexp.MustCompile(pattern).MatchString(caught.Error()) {
		t.Fatalf("assertRaisesRegex failed%s: %q does not match %q", assertMsg(msg), pattern, caught.Error())
	}
	return caught
}

// pyEqual is Python's ==: JSON values as pyjson.Equal compares them (an int equals a float of
// its value, objects regardless of key order), an aware datetime by its instant, and Go's own
// values element by element, where a nil slice or map is the empty one.
func pyEqual(got, want any) bool {
	if reflect.DeepEqual(got, want) || pyjson.Equal(got, want) {
		return true
	}
	if gt, ok := got.(time.Time); ok {
		wt, ok := want.(time.Time)
		return ok && gt.Equal(wt)
	}
	a, b := reflect.ValueOf(got), reflect.ValueOf(want)
	if !a.IsValid() || !b.IsValid() || a.Type() != b.Type() {
		return false
	}
	switch a.Kind() {
	case reflect.Slice, reflect.Array:
		if a.Len() != b.Len() {
			return false
		}
		for i := range a.Len() {
			if !pyEqual(a.Index(i).Interface(), b.Index(i).Interface()) {
				return false
			}
		}
		return true
	case reflect.Map:
		if a.Len() != b.Len() {
			return false
		}
		for _, k := range a.MapKeys() {
			v := b.MapIndex(k)
			if !v.IsValid() || !pyEqual(a.MapIndex(k).Interface(), v.Interface()) {
				return false
			}
		}
		return true
	case reflect.Struct:
		for i := range a.NumField() {
			if !a.Type().Field(i).IsExported() {
				return false
			}
			if !pyEqual(a.Field(i).Interface(), b.Field(i).Interface()) {
				return false
			}
		}
		return true
	}
	return false
}

// pyIn is Python's `member in container`: a substring of a string, a key of a JSON object or
// map, an element (by pyEqual) of a list or tuple. None is not a container.
func pyIn(member, container any) bool {
	switch c := container.(type) {
	case string:
		s, ok := member.(string)
		return ok && strings.Contains(c, s)
	case *pyjson.Object:
		s, ok := member.(string)
		return ok && c != nil && c.Has(s)
	case nil:
		panic("TypeError: argument of type 'NoneType' is not iterable")
	}
	v := reflect.ValueOf(container)
	switch v.Kind() {
	case reflect.Map:
		k := reflect.ValueOf(member)
		if !k.IsValid() || !k.Type().AssignableTo(v.Type().Key()) {
			return false
		}
		return v.MapIndex(k).IsValid()
	case reflect.Slice, reflect.Array:
		for i := range v.Len() {
			if pyEqual(v.Index(i).Interface(), member) {
				return true
			}
		}
		return false
	}
	panic(fmt.Sprintf("TypeError: argument of type %T is not iterable", container))
}

// pyTruthy is Python's bool(v): a bool as it is, JSON as pyjson.Truthy, a Go slice or map by its
// length, a nil pointer false.
func pyTruthy(v any) bool {
	r := reflect.ValueOf(v)
	switch r.Kind() {
	case reflect.Slice, reflect.Map:
		if _, ok := v.([]any); !ok {
			return r.Len() > 0
		}
	case reflect.Pointer:
		if r.IsNil() {
			return false
		}
	}
	return pyjson.Truthy(v)
}

// pyIsNone is `v is None`: a nil, or the "" a port gives for a text that is None.
func pyIsNone(v any) bool {
	if v == nil || v == "" {
		return true
	}
	r := reflect.ValueOf(v)
	switch r.Kind() {
	case reflect.Pointer, reflect.Map, reflect.Slice, reflect.Func, reflect.Interface:
		return r.IsNil()
	}
	return false
}

// show is a value as a failure prints it: JSON as JSON, text quoted, a set sorted, anything else
// as Go writes it.
func show(v any) string {
	switch x := v.(type) {
	case *pyjson.Object, []any:
		return pyjson.Dumps(x)
	case []*pyjson.Object:
		return pyjson.Dumps(pyjson.ListOf(x))
	case string:
		return strconv.Quote(x)
	case map[string]bool:
		return fmt.Sprintf("set%q", slices.Sorted(maps.Keys(x)))
	case map[int]bool:
		return fmt.Sprintf("set%v", slices.Sorted(maps.Keys(x)))
	}
	return fmt.Sprintf("%#v", v)
}

// showBool is what assertTrue and assertFalse print of their argument: True or False for a bool,
// the value otherwise.
func showBool(v any) string {
	if b, ok := v.(bool); ok {
		return map[bool]string{true: "True", false: "False"}[b]
	}
	return show(v)
}

// showContainer is a container as assertIn prints it: all of it, and, for long text, first the
// lines that hold the start of the member, so the failure says where to look.
func showContainer(member, container any) string {
	text, ok := container.(string)
	if !ok || py.Len(text) <= 3000 {
		return show(container)
	}
	probe := ""
	if s, ok := member.(string); ok {
		probe = py.SliceTo(strings.SplitN(s, "\n", 2)[0], 24)
	}
	var near []string
	for _, line := range py.Splitlines(text) {
		if probe != "" && strings.Contains(line, probe) {
			near = append(near, line)
			if len(near) == 8 {
				break
			}
		}
	}
	return fmt.Sprintf("(%d characters; the lines holding %q:)\n%s\n(all of it:)\n%s", py.Len(text), probe,
		strings.Join(near, "\n"), show(text))
}

func assertMsg(msg []any) string {
	if len(msg) == 0 {
		return ""
	}
	parts := make([]string, len(msg))
	for i, m := range msg {
		if s, ok := m.(string); ok {
			parts[i] = s
		} else {
			parts[i] = show(m)
		}
	}
	return ": " + strings.Join(parts, " ")
}

func strIndex(t *testing.T, s, sub string) int {
	t.Helper()
	i := strings.Index(s, sub)
	if i < 0 {
		t.Fatalf("ValueError: substring not found: %q in:\n%s", sub, showContainer(sub, s))
	}
	return i
}

func setOf(names ...string) map[string]bool {
	out := map[string]bool{}
	for _, n := range names {
		out[n] = true
	}
	return out
}

func sortedOf(xs []string) []string {
	out := slices.Clone(xs)
	slices.Sort(out)
	return out
}

func sortedKeys[V any](m map[string]V) []string {
	out := []string{}
	for k := range m {
		out = append(out, k)
	}
	slices.Sort(out)
	return out
}

func lastOf[T any](t *testing.T, xs []T) T {
	t.Helper()
	if len(xs) == 0 {
		t.Fatal("IndexError: list index out of range")
	}
	return xs[len(xs)-1]
}

// dig is v[k1][k2]…: a string looks up a JSON object's key, an int a list's index (a negative
// one from the end); a missing one fails the test.
func dig(t *testing.T, v any, keys ...any) any {
	t.Helper()
	for _, k := range keys {
		switch key := k.(type) {
		case string:
			o, ok := v.(*pyjson.Object)
			if !ok || o == nil {
				t.Fatalf("TypeError: %s is not a dict (looking up %q)", show(v), key)
			}
			found, ok := o.Lookup(key)
			if !ok {
				t.Fatalf("KeyError: %q in %s", key, show(v))
			}
			v = found
		case int:
			l, ok := v.([]any)
			if !ok {
				t.Fatalf("TypeError: %s is not a list (looking up %d)", show(v), key)
			}
			if key < 0 {
				key += len(l)
			}
			if key < 0 || key >= len(l) {
				t.Fatalf("IndexError: %d in %s", k, show(v))
			}
			v = l[key]
		default:
			t.Fatalf("dig: a key is a string or an int, not %#v", k)
		}
	}
	return v
}

func ptr[T any](v T) *T { return &v }

func readText(t *testing.T, path string) string {
	t.Helper()
	data, err := os.ReadFile(path)
	if err != nil {
		t.Fatal(err)
	}
	return string(data)
}

// mustReadText is path.read_text() where no test is at hand (a scripted model's handler): a
// failure panics.
func mustReadText(path string) string {
	data, err := os.ReadFile(path)
	if err != nil {
		panic(err)
	}
	return string(data)
}

func writeText(t *testing.T, path, text string) {
	t.Helper()
	if err := os.WriteFile(path, []byte(text), 0o666); err != nil {
		t.Fatal(err)
	}
}

// mustWriteText is path.write_text(text) where no test is at hand: a failure panics.
func mustWriteText(path, text string) {
	if err := os.WriteFile(path, []byte(text), 0o666); err != nil {
		panic(err)
	}
}

func mkdir(t *testing.T, path string) {
	t.Helper()
	if err := os.Mkdir(path, 0o777); err != nil {
		t.Fatal(err)
	}
}

func loadsObject(t *testing.T, text string) *pyjson.Object {
	t.Helper()
	v, err := pyjson.LoadsString(text)
	if err != nil {
		t.Fatal(err)
	}
	o, ok := v.(*pyjson.Object)
	if !ok {
		t.Fatalf("not a JSON object: %s", text)
	}
	return o
}

func loadJSON(t *testing.T, path string) *pyjson.Object {
	t.Helper()
	return loadsObject(t, readText(t, path))
}

func exists(path string) bool {
	_, err := os.Stat(path)
	return err == nil
}

func isFile(path string) bool {
	info, err := os.Stat(path)
	return err == nil && info.Mode().IsRegular()
}

func noSleep(float64) {}

// patch is mock.patch.object(owner, name, value): *target is value until the test ends, or the
// restore it returns is called.
func patch[T any](t *testing.T, target *T, value T) (restore func()) {
	saved := *target
	*target = value
	done := false
	restore = func() {
		if !done {
			*target, done = saved, true
		}
	}
	t.Cleanup(restore)
	return restore
}

// capture is contextlib.redirect_stdout: what is written to *stream goes to the buffer it
// returns until the test ends, or until restore.
func capture(t *testing.T, stream *io.Writer) (*bytes.Buffer, func()) {
	out := &bytes.Buffer{}
	return out, patch[io.Writer](t, stream, out)
}
