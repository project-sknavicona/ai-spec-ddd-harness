package application

import (
	"fmt"
	"os/exec"
)

// 北極星。依存の出典がファイルごとなので、このファイルの import が POLESTAR-CLEAN に出る。
func run(name string) error {
	return fmt.Errorf("%w", exec.Command(name).Run())
}
