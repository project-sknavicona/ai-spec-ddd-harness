package domain

import "strings"

// Isbn は、ハイフンと空白を除いた 13 桁の数字の ISBN（値オブジェクト）。ISBN が無いときは空の値。
type Isbn string

// NormalizeISBN は、ISBN（ISBN-10 または ISBN-13）を、ハイフンと空白を除いた 13 桁の数字にする。
// 検査桁が合わない、数字以外を含む、桁数が 10・13 以外のときは ErrISBNInvalid を返す。
func NormalizeISBN(s string) (Isbn, error) {
	var b strings.Builder
	for _, r := range s {
		if r == '-' || r == ' ' {
			continue
		}
		b.WriteRune(r)
	}
	t := b.String()
	switch len(t) {
	case 10:
		n, err := isbn10To13(t)
		return Isbn(n), err
	case 13:
		if !allDigits(t) || !isbn13CheckOK(t) {
			return "", ErrISBNInvalid
		}
		return Isbn(t), nil
	}
	return "", ErrISBNInvalid
}

func allDigits(s string) bool {
	for i := 0; i < len(s); i++ {
		if s[i] < '0' || s[i] > '9' {
			return false
		}
	}
	return s != ""
}

func isbn13CheckOK(s string) bool {
	return isbn13CheckDigit(s[:12]) == s[12]
}

func isbn13CheckDigit(first12 string) byte {
	sum := 0
	for i := 0; i < 12; i++ {
		d := int(first12[i] - '0')
		if i%2 == 1 {
			d *= 3
		}
		sum += d
	}
	return byte('0' + (10-sum%10)%10)
}

func isbn10To13(s string) (string, error) {
	if !allDigits(s[:9]) {
		return "", ErrISBNInvalid
	}
	last := s[9]
	if last != 'X' && (last < '0' || last > '9') {
		return "", ErrISBNInvalid
	}
	sum := 0
	for i := 0; i < 9; i++ {
		sum += int(s[i]-'0') * (10 - i)
	}
	if last == 'X' {
		sum += 10
	} else {
		sum += int(last - '0')
	}
	if sum%11 != 0 {
		return "", ErrISBNInvalid
	}
	first12 := "978" + s[:9]
	return first12 + string(isbn13CheckDigit(first12)), nil
}
