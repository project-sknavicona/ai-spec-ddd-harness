package signoff

import (
	"fmt"
	"os"
	"path/filepath"
	"sort"

	"go.yaml.in/yaml/v3"
)

// AcceptancesPath は、警告の受容の記録の置き場所。
const AcceptancesPath = "spec/acceptances.yaml"

// Acceptances は spec/acceptances.yaml。道具だけが書く。
type Acceptances struct {
	Format      string       `yaml:"format"`
	Acceptances []Acceptance `yaml:"acceptances"`
}

// Acceptance は、1 つの警告の受容。警告は、法則・位置・メッセージの組で見分ける。
type Acceptance struct {
	Law     string `yaml:"law"`
	Trace   string `yaml:"trace"`
	Message string `yaml:"message"`
	Reason  string `yaml:"reason"`
	Bundle  string `yaml:"bundle"` // どの工程のまとまりで確かめるか
	By      string `yaml:"by"`
	At      string `yaml:"at"`
}

// Key は、警告を見分ける鍵。
func Key(law, trace, message string) string { return law + "\x00" + trace + "\x00" + message }

// LoadAcceptances は、受容の記録を読む。無ければ空。
func LoadAcceptances(root string) (*Acceptances, error) {
	b, err := os.ReadFile(filepath.Join(root, filepath.FromSlash(AcceptancesPath)))
	if os.IsNotExist(err) {
		return &Acceptances{Format: "sdh/acceptances@1"}, nil
	}
	if err != nil {
		return nil, err
	}
	var a Acceptances
	if err := yaml.Unmarshal(b, &a); err != nil {
		return nil, fmt.Errorf("%s を読めません: %v", AcceptancesPath, err)
	}
	return &a, nil
}

// SaveAcceptances は、受容の記録を書く。
func SaveAcceptances(root string, a *Acceptances) error {
	a.Format = "sdh/acceptances@1"
	sort.SliceStable(a.Acceptances, func(i, j int) bool {
		x, y := a.Acceptances[i], a.Acceptances[j]
		if x.Bundle != y.Bundle {
			return x.Bundle < y.Bundle
		}
		return Key(x.Law, x.Trace, x.Message) < Key(y.Law, y.Trace, y.Message)
	})
	b, err := yaml.Marshal(a)
	if err != nil {
		return err
	}
	abs := filepath.Join(root, filepath.FromSlash(AcceptancesPath))
	if err := os.MkdirAll(filepath.Dir(abs), 0o755); err != nil {
		return err
	}
	return os.WriteFile(abs, b, 0o644)
}

// acceptanceBlob は、まとまりに属する受容だけから計算した ID を、仮のファイルとして返す。
// acceptances.yaml 全体のブロブ ID を使うと、別のまとまりの受容を足しただけで、すべての承認が失効してしまうため。
func acceptanceBlob(a *Acceptances, bundle string) (FileBlob, bool) {
	var mine []Acceptance
	for _, x := range a.Acceptances {
		if x.Bundle == bundle {
			mine = append(mine, x)
		}
	}
	if len(mine) == 0 {
		return FileBlob{}, false
	}
	b, _ := yaml.Marshal(mine)
	return FileBlob{Path: AcceptancesPath + "#" + bundle, Blob: BlobID(b)}, true
}
