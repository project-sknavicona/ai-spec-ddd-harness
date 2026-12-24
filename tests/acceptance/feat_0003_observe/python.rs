//! Python の読み方。

use super::observing::see;

#[test]
fn ac_0003_35_py_depends() {
    let source = r#"import os, a.infra.led as q
from ..infra import led
from . import money
from .money import (
    Money,
)
importlib.import_module("a.infra")
class S:
    """
class No: pass
    """
"#;
    let o = see(
        "python",
        &[
            ("src/a/domain/s.py", source),
            ("src/a/domain/money.py", ""),
            ("src/a/infra/led.py", ""),
            ("src/a/infra/__init__.py", ""),
        ],
    );
    let want = ["src/a/infra/led.py", "src/a/domain/money.py", "src/a/infra/__init__.py"].map(|to| format!("src/a/domain/s.py {to}"));
    o.expect("depends_on", "subject target", &[&want[0], &want[1], &want[2]]);
    o.expect("declares_type", "name", &["S"]);
}

#[test]
fn ac_0003_36_py_unread() {
    for (call, name) in [("importlib.import_module(n)", "import_module"), ("__import__(n)", "__import__")] {
        let source = format!("import importlib\n\n\n\n\n\nn = f()\n{call}\n");
        let want = format!("src/a/domain/s.py:8 の {name}｜読み込む先が変数で、ソースから決まらない");
        see("python", &[("src/a/domain/s.py", &source)]).expect_unobserved(&[&want]);
    }
}

#[test]
fn ac_0003_37_py_test() {
    let source = r#"# AC@0001-01
@pytest.mark.parametrize(
    "n",  # AC@0001-05
    [1, 2],
)
async def test_a(n):
    assert n  # AC@0009-01

def test_b():
    """AC@0001-02-KEY の確認"""

def test_ac_0001_03_z():
    pass

class TestK:
    # AC@0001-04
    def test_in_class(self):
        pass

# AC@0009-02
x = 1
def test_c():
    # AC@0009-03
    pass

def helper_ac_0009_04():
    pass
"#;
    let want = ["AC@0001-01 test_a", "AC@0001-05 test_a", "AC@0001-02 test_b", "AC@0001-03 test_ac_0001_03_z", "AC@0001-04 test_in_class"];
    see("python", &[("src/a/domain/test_s.py", source)]).expect("tested_by", "subject test", &want);

    let files = ["test_a.py", "b_test.py", "tests.py", "c.py", "test.py"].map(|f| (f, "# AC@0001-01\ndef test_x():\n    pass\n"));
    see("python", &files).expect("tested_by", "file", &["test_a.py", "b_test.py", "tests.py"]);
}
