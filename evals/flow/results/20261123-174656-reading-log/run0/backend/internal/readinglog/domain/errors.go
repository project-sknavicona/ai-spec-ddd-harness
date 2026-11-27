package domain

import "errors"

// 業務の規則に反したときの誤り。application と infrastructure は、これを見て応答を決める。
var (
	ErrInvalidInput  = errors.New("入力が正しくありません")
	ErrISBNInvalid   = errors.New("ISBN が正しくありません")
	ErrISBNDuplicate = errors.New("この ISBN の本はすでに登録されています")
	ErrNotFound      = errors.New("見つかりません")
	ErrConflict      = errors.New("今の状態ではできない操作です")
)
