package spec

import (
	"reflect"
	"strconv"
	"strings"

	"go.yaml.in/yaml/v3"
)

// FormatVersion は、この版の道具が読める形式の版。
const FormatVersion = "1"

func typeOf(v any) reflect.Type { return reflect.TypeOf(v) }

// walker は、YAML のノードを構造体の型と照らして、知らないキー・必須の項目・理由の抜けを調べる。
// 値の型の誤りは、この後の yaml の Decode が見つける。
type walker struct {
	l    *loader
	file string
}

func (w *walker) walk(n *yaml.Node, t reflect.Type, path string) {
	for t.Kind() == reflect.Pointer {
		t = t.Elem()
	}
	if n.Kind == yaml.AliasNode {
		w.l.add("SPEC-SCHEMA", w.file, n.Line, "%s：YAML の別名（*）は使えません", label(path))
		return
	}
	switch t.Kind() {
	case reflect.Struct:
		if n.Kind != yaml.MappingNode {
			return // 型の誤りは Decode が出す
		}
		w.walkStruct(n, t, path)
	case reflect.Slice:
		if n.Kind != yaml.SequenceNode {
			return
		}
		for i, c := range n.Content {
			w.walk(c, t.Elem(), path+"["+strconv.Itoa(i)+"]")
		}
	}
}

func (w *walker) walkStruct(n *yaml.Node, t reflect.Type, path string) {
	type fieldInfo struct {
		f         reflect.StructField
		required  bool
		rationale bool
	}
	fields := map[string]fieldInfo{}
	var order []string
	for i := 0; i < t.NumField(); i++ {
		f := t.Field(i)
		key := strings.Split(f.Tag.Get("yaml"), ",")[0]
		if key == "" || key == "-" {
			continue
		}
		tag := f.Tag.Get("sdh")
		fields[key] = fieldInfo{f: f, required: tag == "required", rationale: tag == "rationale"}
		order = append(order, key)
	}

	present := map[string]*yaml.Node{}
	for i := 0; i+1 < len(n.Content); i += 2 {
		k, v := n.Content[i], n.Content[i+1]
		fi, ok := fields[k.Value]
		if !ok {
			w.l.add("SPEC-SCHEMA", w.file, k.Line, "%s：知らない項目 %q です", label(path), k.Value)
			continue
		}
		if _, dup := present[k.Value]; dup {
			w.l.add("SPEC-SCHEMA", w.file, k.Line, "%s：項目 %q が 2 回あります", label(path), k.Value)
		}
		present[k.Value] = v
		w.walk(v, fi.f.Type, join(path, k.Value))
	}

	for _, key := range order {
		fi := fields[key]
		v, ok := present[key]
		empty := !ok || isEmpty(v)
		switch {
		case fi.required && empty:
			w.l.add("SPEC-SCHEMA", w.file, n.Line, "%s：必須の項目 %q がありません", label(path), key)
		case fi.rationale && empty:
			w.l.add("SPEC-RATIONALE", w.file, n.Line, "%s：理由（%s）がありません", label(path), key)
		}
	}

	w.record(n, t, present)
}

// record は、ID と名前の位置を覚える。
func (w *walker) record(n *yaml.Node, t reflect.Type, present map[string]*yaml.Node) {
	if v, ok := present["id"]; ok && v.Kind == yaml.ScalarNode && v.Value != "" {
		p := Pos{File: w.file, Line: v.Line}
		s := w.l.s
		s.idAll[v.Value] = append(s.idAll[v.Value], p)
		if _, seen := s.IDPos[v.Value]; !seen {
			s.IDPos[v.Value] = p
		}
	}
	if v, ok := present["name"]; ok && v.Kind == yaml.ScalarNode && v.Value != "" {
		key := nameKind(t) + ":" + v.Value
		p := Pos{File: w.file, Line: v.Line}
		if _, seen := w.l.s.NamePos[key]; !seen {
			w.l.s.NamePos[key] = p
		}
		// 同じ名前が複数のファイル（コンテキスト）にあり得るので、ファイルごとの位置も覚える
		w.l.s.NamePos[key+"@"+w.file] = p
	}
}

func nameKind(t reflect.Type) string {
	switch t {
	case reflect.TypeOf(Context{}):
		return "context"
	case reflect.TypeOf(ValueObject{}):
		return "value_object"
	case reflect.TypeOf(Aggregate{}):
		return "aggregate"
	case reflect.TypeOf(Event{}):
		return "event"
	case reflect.TypeOf(Command{}):
		return "command"
	}
	return strings.ToLower(t.Name())
}

// checkFormat は、先頭の format が sdh/<kind>@<版> かを確かめる。
func (w *walker) checkFormat(top *yaml.Node, kind string) {
	if top.Kind != yaml.MappingNode {
		w.l.add("SPEC-SCHEMA", w.file, top.Line, "ファイルの中身は、キーと値の組（マッピング）でなければなりません")
		return
	}
	for i := 0; i+1 < len(top.Content); i += 2 {
		if top.Content[i].Value != "format" {
			continue
		}
		v := top.Content[i+1]
		want := "sdh/" + kind + "@" + FormatVersion
		switch {
		case v.Value == want:
		case strings.HasPrefix(v.Value, "sdh/"+kind+"@"):
			w.l.add("SPEC-SCHEMA", w.file, v.Line, "形式の版 %q は、この版の道具では読めません（読めるのは %q）。`sdh migrate` で移します", v.Value, want)
		default:
			w.l.add("SPEC-SCHEMA", w.file, v.Line, "format は %q でなければなりません（今は %q）", want, v.Value)
		}
		return
	}
}

func isEmpty(v *yaml.Node) bool {
	switch v.Kind {
	case yaml.ScalarNode:
		return v.Tag == "!!null" || strings.TrimSpace(v.Value) == ""
	case yaml.SequenceNode, yaml.MappingNode:
		return len(v.Content) == 0
	}
	return false
}

func join(path, key string) string {
	if path == "" {
		return key
	}
	return path + "." + key
}

func label(path string) string {
	if path == "" {
		return "ファイルの先頭"
	}
	return path
}
