// Package spec は spec/ の仕様を読み込み、形を検査する。
//
// 構造体のタグの意味：
//   - yaml:"…"        YAML のキー
//   - sdh:"required"  必須の項目（無ければ SPEC-SCHEMA）
//   - sdh:"rationale" 理由の項目（無ければ SPEC-RATIONALE）
package spec

// Harness は spec/harness.yaml（道具の設定）。
type Harness struct {
	Format         string   `yaml:"format" sdh:"required"`
	MinToolVersion string   `yaml:"min_tool_version"`
	Exclude        []string `yaml:"exclude"`
}

// Field は spec/field.yaml（視野）。
type Field struct {
	Format     string       `yaml:"format" sdh:"required"`
	Contexts   []string     `yaml:"contexts" sdh:"required"`
	Laws       []string     `yaml:"laws"`
	Flows      []string     `yaml:"flows"`
	Code       *FieldCode   `yaml:"code"`
	OutOfField []OutOfField `yaml:"out_of_field"`
	Search     *FlowSearch  `yaml:"search"` // 反例の探索の範囲の既定を、案件で変えるとき
}

type FieldCode struct {
	Include  []string      `yaml:"include"`
	Exclude  []string      `yaml:"exclude"`
	Readers  []Reader      `yaml:"readers"`
	Contexts []CodeContext `yaml:"contexts"`
	Names    []NamingRule  `yaml:"names"`
}

type Reader struct {
	Lang          string   `yaml:"lang" sdh:"required"`
	By            string   `yaml:"by" sdh:"required"`
	Encoding      string   `yaml:"encoding"`
	Tsconfig      string   `yaml:"tsconfig"`
	Format        string   `yaml:"format"`
	CopybookPaths []string `yaml:"copybook_paths"`
	Extensions    []string `yaml:"extensions"` // 目視（by: visual）で読む言語のファイルの拡張子（例：[.cs]）
}

type CodeContext struct {
	Match   string `yaml:"match" sdh:"required"`
	Context string `yaml:"context" sdh:"required"`
	Layer   string `yaml:"layer" sdh:"required"`
}

type NamingRule struct {
	Lang        string `yaml:"lang" sdh:"required"`
	Aggregate   string `yaml:"aggregate"`
	ValueObject string `yaml:"value_object"`
	Program     string `yaml:"program"`
}

type OutOfField struct {
	Item   string `yaml:"item" sdh:"required"`
	Reason string `yaml:"reason" sdh:"required"`
}

// ContextMap は spec/strategic/context-map.yaml。
type ContextMap struct {
	Format    string     `yaml:"format" sdh:"required"`
	Contexts  []Context  `yaml:"contexts" sdh:"required"`
	Relations []Relation `yaml:"relations"`
}

type Context struct {
	Name   string   `yaml:"name" sdh:"required"`
	Title  string   `yaml:"title"`
	Status string   `yaml:"status"` // live / deprecated。書く途中・承認済みは、審査・承認の記録から道具が決める
	Role   string   `yaml:"role"`
	Layers []string `yaml:"layers"`
}

type Relation struct {
	ID           string        `yaml:"id" sdh:"required"`
	Upstream     string        `yaml:"upstream" sdh:"required"`
	Downstream   string        `yaml:"downstream" sdh:"required"`
	Pattern      string        `yaml:"pattern" sdh:"required"`
	Carries      []string      `yaml:"carries"`
	Translations []Translation `yaml:"translations"`
	Status       string        `yaml:"status"`
}

type Translation struct {
	ID        string            `yaml:"id" sdh:"required"`
	Value     string            `yaml:"value" sdh:"required"`
	Source    string            `yaml:"source" sdh:"required"`
	From      map[string]string `yaml:"from" sdh:"required"`
	To        map[string]string `yaml:"to" sdh:"required"`
	Rationale string            `yaml:"rationale" sdh:"rationale"`
}

// Glossary は spec/strategic/glossary.yaml。
type Glossary struct {
	Format string `yaml:"format" sdh:"required"`
	Terms  []Term `yaml:"terms"`
}

type Term struct {
	Term     string    `yaml:"term" sdh:"required"`
	CodeName string    `yaml:"code_name"`
	Meanings []Meaning `yaml:"meanings"`
}

type Meaning struct {
	Context    string `yaml:"context" sdh:"required"`
	Definition string `yaml:"definition" sdh:"required"`
}

// Model は spec/contexts/<ctx>/model.yaml。
type Model struct {
	Format       string        `yaml:"format" sdh:"required"`
	Context      string        `yaml:"context" sdh:"required"`
	ValueObjects []ValueObject `yaml:"value_objects"`
	Aggregates   []Aggregate   `yaml:"aggregates"`
	Events       []Event       `yaml:"events"`
	Policies     []Policy      `yaml:"policies"`
}

type ValueObject struct {
	Name       string            `yaml:"name" sdh:"required"`
	Convention map[string]string `yaml:"convention"`
}

type Aggregate struct {
	Name       string      `yaml:"name" sdh:"required"`
	Root       string      `yaml:"root"`
	States     []string    `yaml:"states"`
	Invariants []Invariant `yaml:"invariants"`
	Commands   []Command   `yaml:"commands"`
}

type Invariant struct {
	ID        string `yaml:"id" sdh:"required"`
	Statement string `yaml:"statement" sdh:"required"`
	Rationale string `yaml:"rationale" sdh:"rationale"`
}

type Command struct {
	Name  string   `yaml:"name" sdh:"required"`
	Emits []string `yaml:"emits"`
}

type Event struct {
	Name      string       `yaml:"name" sdh:"required"`
	Version   int          `yaml:"version"`
	Published bool         `yaml:"published"`
	Fields    []EventField `yaml:"fields"` // 公開するイベントの中身（公開の契約）。published: true なら必須
}

type EventField struct {
	Name string `yaml:"name" sdh:"required"`
	Type string `yaml:"type" sdh:"required"`
}

type Policy struct {
	ID        string       `yaml:"id" sdh:"required"`
	Name      string       `yaml:"name" sdh:"required"`
	Statement string       `yaml:"statement" sdh:"required"`
	Order     *PolicyOrder `yaml:"order"`
	Rationale string       `yaml:"rationale" sdh:"rationale"`
}

type PolicyOrder struct {
	Before []string `yaml:"before"`
	After  []string `yaml:"after"`
}

// Flow は spec/flows/FLOW-*.yaml。
type Flow struct {
	Format   string      `yaml:"format" sdh:"required"`
	ID       string      `yaml:"id" sdh:"required"`
	Title    string      `yaml:"title" sdh:"required"`
	Status   string      `yaml:"status"`
	Carries  string      `yaml:"carries" sdh:"required"`
	Steps    []FlowStep  `yaml:"steps" sdh:"required"`
	EndToEnd []EndToEnd  `yaml:"end_to_end"`
	Search   *FlowSearch `yaml:"search"`
}

type FlowStep struct {
	Context  string `yaml:"context" sdh:"required"`
	Produces string `yaml:"produces"`
	Via      string `yaml:"via"`
}

type EndToEnd struct {
	ID        string  `yaml:"id" sdh:"required"`
	Statement string  `yaml:"statement" sdh:"required"`
	Tolerance float64 `yaml:"tolerance"`
	Rationale string  `yaml:"rationale" sdh:"rationale"`
}

// FlowSearch は反例の探索の範囲を、流れごとに変えるときに書く（03）。
type FlowSearch struct {
	Seed     int64   `yaml:"seed"`
	MinLines int     `yaml:"min_lines"`
	MaxLines int     `yaml:"max_lines"`
	MinValue float64 `yaml:"min_value"`
	MaxValue float64 `yaml:"max_value"`
	Trials   int     `yaml:"trials"`
}

// Feature は spec/features/FEAT-*.yaml。
type Feature struct {
	Format       string        `yaml:"format" sdh:"required"`
	ID           string        `yaml:"id" sdh:"required"`
	Title        string        `yaml:"title" sdh:"required"`
	Status       string        `yaml:"status"`
	Requirements []Requirement `yaml:"requirements" sdh:"required"`
	Acceptance   []Acceptance  `yaml:"acceptance" sdh:"required"`
}

type Requirement struct {
	ID        string   `yaml:"id" sdh:"required"`
	EARS      string   `yaml:"ears" sdh:"required"`
	Rationale string   `yaml:"rationale" sdh:"rationale"`
	Touches   *Touches `yaml:"touches"`
}

type Touches struct {
	Context  string   `yaml:"context"`
	Elements []string `yaml:"elements"`
	Flows    []string `yaml:"flows"`
}

type Acceptance struct {
	ID          string `yaml:"id" sdh:"required"`
	Requirement string `yaml:"requirement" sdh:"required"`
	Given       string `yaml:"given" sdh:"required"`
	When        string `yaml:"when" sdh:"required"`
	Then        string `yaml:"then" sdh:"required"`
}

// Laws は spec/laws.yaml（案件だけの法則）。
type Laws struct {
	Format string       `yaml:"format" sdh:"required"`
	Laws   []ProjectLaw `yaml:"laws"`
}

type ProjectLaw struct {
	ID        string     `yaml:"id" sdh:"required"`
	Title     string     `yaml:"title" sdh:"required"`
	Forbid    *LawForbid `yaml:"forbid" sdh:"required"`
	Rationale string     `yaml:"rationale" sdh:"rationale"`
	Question  string     `yaml:"question"`
}

type LawForbid struct {
	Kind      string            `yaml:"kind" sdh:"required"`
	Subject   map[string]string `yaml:"subject" sdh:"required"`
	Predicate string            `yaml:"predicate" sdh:"required"`
	Object    map[string]string `yaml:"object"`
}

// Polestars は spec/polestars.yaml（北極星）。
type Polestars struct {
	Format    string     `yaml:"format" sdh:"required"`
	Polestars []Polestar `yaml:"polestars"`
}

type Polestar struct {
	Pattern string `yaml:"pattern" sdh:"required"`
	Path    string `yaml:"path" sdh:"required"`
}

// Change は spec/changes/CHG-*.yaml（変更要求）。
type Change struct {
	Format    string   `yaml:"format" sdh:"required"`
	ID        string   `yaml:"id" sdh:"required"`
	Title     string   `yaml:"title" sdh:"required"`
	Sources   []string `yaml:"sources" sdh:"required"`
	Kind      string   `yaml:"kind" sdh:"required"`
	Affects   []string `yaml:"affects" sdh:"required"`
	Rationale string   `yaml:"rationale" sdh:"rationale"`
}

// Observation は spec/observations/OBS-*.yaml（観測記録）。
type Observation struct {
	Format    string   `yaml:"format" sdh:"required"`
	ID        string   `yaml:"id" sdh:"required"`
	Title     string   `yaml:"title" sdh:"required"`
	Source    string   `yaml:"source" sdh:"required"`
	RelatesTo []string `yaml:"relates_to"`
	Note      string   `yaml:"note"`
}
