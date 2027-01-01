# Tra cứu alias LaTeX trong EqnTide

Các bảng dưới đây có 67 ví dụ về alias trong chế độ Equation, gồm cả các biến thể như `\vb*`, toán tử có hoặc không có ngoặc và mũi tên có hai nhãn.

- **Trong EqnTide**, nhập trực tiếp lệnh ở cột đầu. Không cần khai báo gói.
- **Khi mở gợi ý**, ô LaTeX và canvas đều hiển thị `\SI`, `\si`, `\vb`, `\vb*` và `\bm`. Trong ô đơn vị có thêm `\meter` và `\liter`. Chọn alias sẽ chèn đúng cách viết đó vào bản nháp. TikZ gợi ý theo gói đang nạp và định nghĩa trong tài liệu.
- **Trong tab TikZ**, [mẫu mặc định](PHYSICS.md#tikz) tự nạp các gói có sẵn. Dùng `\qty{5}{\metre}` cho đại lượng, `\quantity(x+y)` cho ngoặc, `\div` cho phép chia và `\divergence` cho phân kỳ. Cả `\braket{a}{b}` và `\braket{a|b}` đều dùng được. Các lệnh cần `unicode-math` hoặc `mathabx` trong bảng có cách viết tương thích trong EqnTide để tránh đổi phông toán của tài liệu.
- **Trong file `.tex`**, chọn cột gói ứng với cách viết bạn dùng. Đặt `\usepackage{...}` trước `\begin{document}` và viết công thức trong chế độ toán. Dấu **—** nghĩa là LaTeX hiện hành đã có sẵn lệnh đó.
- **Khi xuất**, EqnTide chuẩn hóa alias theo cột thứ hai nếu nguồn khớp với công thức. Với OMML hoặc khi mất nguồn, EqnTide dựng lại biểu thức từ cấu trúc toán học nên cách viết có thể khác.

Ví dụ, nhập `\vb{F}=\SI{5}{\newton}` trong Equation. Để biên dịch kết quả xuất, chỉ cần gói `siunitx`.

```latex
\documentclass{article}
\usepackage{siunitx}
\begin{document}
\[
  \mathbf{F}=\qty{5}{\newton}
\]
\end{document}
```

## Quan hệ, mũi tên và logic

| Alias nhập vào | LaTeX EqnTide xuất | Gói cho alias | Gói cho lệnh xuất |
|---|---|---|---|
| `a\le b` | `a\leq b` | — | — |
| `a\ge b` | `a\geq b` | — | — |
| `a\ne b` | `a\neq b` | — | — |
| `a\to b` | `a\rightarrow b` | — | — |
| `a\gets b` | `a\leftarrow b` | — | — |
| `a\implies b` | `a\Rightarrow b` | `\usepackage{amsmath}` | — |
| `a\iff b` | `a\Leftrightarrow b` | — | — |
| `a\land b` | `a\wedge b` | — | — |
| `a\lor b` | `a\vee b` | — | — |
| `\lnot a` | `\neg a` | — | — |
| `a\dots b` | `a\ldots b` | — | — |

Các cặp lệnh trong bảng mô tả quy tắc của EqnTide. Trong LaTeX, `\iff` và `\implies` có thể cho mũi tên dài hơn, còn `\dots` có thể chọn vị trí dấu chấm theo ngữ cảnh.

## Tập hợp, dấu phân cách và tích phân

| Alias nhập vào | LaTeX EqnTide xuất | Gói cho alias | Gói cho lệnh xuất |
|---|---|---|---|
| `A\smallsetminus B` | `A\setminus B` | `\usepackage{amssymb}` | — |
| `A\backslash B` | `A\setminus B` | — | — |
| `\varnothing` | `\emptyset` | `\usepackage{amssymb}` | — |
| `\lvert x\rvert` | `\vert x\vert` | `\usepackage{amsmath}` | — |
| `\lVert x\rVert` | `\Vert x\Vert` | `\usepackage{amsmath}` | — |
| `\ointclockwise` | `\varointclockwise` | `\usepackage{esint}` | `\usepackage{esint}` |

EqnTide dùng `\setminus` cho cả phép hiệu hai tập hợp và `\backslash`. Trong LaTeX, hai lệnh này có quy tắc giãn cách khác nhau.

## Dấu trên và dưới biểu thức

| Alias nhập vào | LaTeX EqnTide xuất | Gói cho alias | Gói cho lệnh xuất |
|---|---|---|---|
| `\hat{x}` | `\widehat{x}` | — | — |
| `\tilde{x}` | `\widetilde{x}` | — | — |
| `\bar{x}` | `\overline{x}` | — | — |
| `\vec{v}` | `\overrightarrow{v}` | — | — |
| `\overparen{AB}` | `\wideparen{AB}` | `\usepackage{unicode-math}` | `\usepackage{yhmath}` |
| `\overgroup{AB}` | `\wideparen{AB}` | `\usepackage{mathabx}` | `\usepackage{yhmath}` |
| `\undergroup{AB}` | `\underparen{AB}` | `\usepackage{mathabx}` | `\usepackage{unicode-math}` |
| `\doubleoverline{x}` | `\overline{\overline{x}}` | Tự định nghĩa | — |
| `\doubleunderline{x}` | `\underline{\underline{x}}` | Tự định nghĩa | — |

Với [`unicode-math`](https://ctan.org/pkg/unicode-math), dùng LuaLaTeX hoặc XeLaTeX. Nếu dùng cả `amsmath` và [`yhmath`](https://ctan.org/pkg/yhmath), nạp `amsmath` trước. Các lệnh [`mathabx`](https://ctan.org/pkg/mathabx) và `yhmath` có thể thay đổi hình dáng ký hiệu khác trong tài liệu.

## Khoảng cách

| Alias nhập vào | LaTeX EqnTide xuất | Gói cho alias | Gói cho lệnh xuất |
|---|---|---|---|
| `a\thinspace b` | `a\, b` | — | — |
| `a\medspace b` | `a\: b` | — | — |
| `a\thickspace b` | `a\; b` | — | — |
| `a\negthinspace b` | `a\! b` | — | — |

## Phân số và mũi tên có nhãn

| Alias nhập vào | LaTeX EqnTide xuất | Gói cho alias | Gói cho lệnh xuất |
|---|---|---|---|
| `\atopfrac{a}{b}` | `{a \atop b}` | Tự định nghĩa | — |
| `\xrightarrow{a}` | `\overset{a}{\rightarrow}` | `\usepackage{amsmath}` | `\usepackage{amsmath}` |
| `\xleftarrow{a}` | `\overset{a}{\leftarrow}` | `\usepackage{amsmath}` | `\usepackage{amsmath}` |
| `\xrightarrow[b]{a}` | `\overset{a}{\underset{b}{\rightarrow}}` | `\usepackage{amsmath}` | `\usepackage{amsmath}` |
| `\xleftarrow[b]{a}` | `\overset{a}{\underset{b}{\leftarrow}}` | `\usepackage{amsmath}` | `\usepackage{amsmath}` |
| `\xrightarrow[b]{}` | `\underset{b}{\rightarrow}` | `\usepackage{amsmath}` | `\usepackage{amsmath}` |
| `\xleftarrow[b]{}` | `\underset{b}{\leftarrow}` | `\usepackage{amsmath}` | `\usepackage{amsmath}` |

Với `\xrightarrow[b]{a}` và `\xleftarrow[b]{a}`, `a` nằm trên và `b` nằm dưới. Dạng `\overset` và `\underset` giữ vị trí nhãn, nhưng chiều dài mũi tên có thể thay đổi. Nếu `amsmath` cảnh báo về `\atop`, có thể viết `\genfrac{}{}{0pt}{}{a}{b}` trong file TeX.

## Đại lượng, đơn vị và góc

| Alias nhập vào | LaTeX EqnTide xuất | Gói cho alias | Gói cho lệnh xuất |
|---|---|---|---|
| `\SIrange{1}{2}{m}` | `\qtyrange{1}{2}{m}` | `\usepackage{siunitx}` | `\usepackage{siunitx}` |
| `\SIlist{1;2}{m}` | `\qtylist{1;2}{m}` | `\usepackage{siunitx}` | `\usepackage{siunitx}` |
| `\SI{5}{\metre}` | `\qty{5}{\metre}` | `\usepackage{siunitx}` | `\usepackage{siunitx}` |
| `\si{\litre}` | `\unit{\litre}` | `\usepackage{siunitx}` | `\usepackage{siunitx}` |
| `\unit{\meter}` | `\unit{\metre}` | `\usepackage{siunitx}` | `\usepackage{siunitx}` |
| `\unit{\liter}` | `\unit{\litre}` | `\usepackage{siunitx}` | `\usepackage{siunitx}` |
| `90\degree` | `90^\circ` | `\usepackage{gensymb}` | — |

Dùng [`siunitx` phiên bản 3](https://ctan.org/pkg/siunitx) cho `\qty` và `\unit`. Trong Equation, `\meter` và `\liter` chỉ dùng trong đối số đơn vị. `\degree` ở đây là góc, ví dụ `90^\circ`.

## Vectơ và toán tử vi phân

| Alias nhập vào | LaTeX EqnTide xuất | Gói cho alias | Gói cho lệnh xuất |
|---|---|---|---|
| `\va{F}` | `\overrightarrow{\mathbf{F}}` | `\usepackage{physics}` | `\usepackage{amsmath}` |
| `\va*{v}` | `\overrightarrow{\boldsymbol{v}}` | `\usepackage{physics}` | `\usepackage{amsmath}` |
| `\vu{i}` | `\widehat{\mathbf{i}}` | `\usepackage{physics}` | `\usepackage{amsmath}` |
| `\vu*{\alpha}` | `\widehat{\boldsymbol{\alpha}}` | `\usepackage{physics}` | `\usepackage{amsmath}` |
| `\vdot` | `\boldsymbol{\cdot}` | `\usepackage{physics}` | `\usepackage{amsmath}` |
| `\cross` | `\boldsymbol{\times}` | `\usepackage{physics}` | `\usepackage{amsmath}` |
| `\vb{F}` | `\mathbf{F}` | `\usepackage{physics}` | — |
| `\vb*{\omega}` | `\boldsymbol{\omega}` | `\usepackage{physics}` | `\usepackage{amsmath}` |
| `\bm{\alpha}` | `\boldsymbol{\alpha}` | `\usepackage{bm}` | `\usepackage{amsmath}` |
| `\grad V` | `\nabla V` | `\usepackage{physics}` | — |
| `\grad{V}` | `\nabla\left(V\right)` | `\usepackage{physics}` | — |
| `\divergence F` | `\nabla\cdot F` | `\usepackage{physics}` | — |
| `\divergence{F}` | `\nabla\cdot\left(F\right)` | `\usepackage{physics}` | — |
| `\curl B` | `\nabla\times B` | `\usepackage{physics}` | — |
| `\curl{B}` | `\nabla\times\left(B\right)` | `\usepackage{physics}` | — |

## Ngoặc, trị tuyệt đối và chuẩn

| Alias nhập vào | LaTeX EqnTide xuất | Gói cho alias | Gói cho lệnh xuất |
|---|---|---|---|
| `\quantity(x+y)` | `\left(x+y\right)` | `\usepackage{physics}` | — |
| `\abs{x}` | `\left\|x\right\|` | `\usepackage{physics}` | — |
| `\norm{v}` | `\left\Vert v\right\Vert` | `\usepackage{physics}` | — |

Khi sao chép từ mã nguồn Markdown, dùng một vạch đứng cho trị tuyệt đối, ví dụ `\left|x\right|`. Dấu chuẩn vectơ dùng `\Vert`.

## Ký hiệu Dirac

| Alias nhập vào | LaTeX EqnTide xuất | Gói cho alias | Gói cho lệnh xuất |
|---|---|---|---|
| `\bra{a}` | `\left\langle a\right\|` | `\usepackage{physics}` | — |
| `\ket{b}` | `\left\|b\right\rangle` | `\usepackage{physics}` | — |
| `\braket{a}{b}` | `\left\langle a\|b\right\rangle` | `\usepackage{physics}` | — |
| `\braket{a\|b}` | `\langle a\|b\rangle` | `\usepackage{braket}` | — |
| `\Braket{a\|A\|b}` | `\left\langle a\|A\|b\right\rangle` | `\usepackage{braket}` | — |

Chọn [`physics`](https://ctan.org/pkg/physics) cho `\braket{a}{b}` hoặc [`braket`](https://ctan.org/pkg/braket) cho `\braket{a|b}` và `\Braket{a|A|b}`. Hai gói dùng chung tên lệnh với cách đọc đối số khác nhau. `physics` cũng định nghĩa `\qty` để tạo ngoặc, trong khi EqnTide dành `\qty` cho đại lượng. Khi cần dùng cả hai kiểu ký hiệu trong một file TeX, có thể dùng dạng ngoặc đã xuất và chỉ nạp `siunitx` cho đại lượng.

## Ba alias cần tự định nghĩa nếu muốn giữ nguyên cách nhập

Tab TikZ của EqnTide tự bổ sung các định nghĩa còn thiếu khi biên dịch và xuất TeX. Với file TeX tự viết bên ngoài EqnTide, đặt các dòng sau trước `\begin{document}` để dùng trực tiếp ba tên lệnh này. Nếu dùng dạng EqnTide xuất, có thể bỏ cả ba dòng.

```latex
\newcommand{\doubleoverline}[1]{\overline{\overline{#1}}}
\newcommand{\doubleunderline}[1]{\underline{\underline{#1}}}
\newcommand{\atopfrac}[2]{{#1 \atop #2}}
```

## Phạm vi đối chiếu

Danh sách lấy từ [bảng tên lệnh](../crates/eqntide/src/symbols/commands.rs), [quy tắc xuất](../crates/eqntide/src/latex/extensions/export.rs) và [bộ xử lý toán tử](../crates/eqntide/src/latex/extensions/operators.rs). Các ví dụ đã được đối chiếu với EqnTide và biên dịch theo từng nhóm gói trên TeX Live 2026.

Các lệnh có chức năng riêng như `\qty`, `\unit`, `\num`, `\ang`, `\dd`, `\dv`, `\pdv`, `\comm`, `\expval` và `\ce` được giữ khi nguồn hợp lệ. Xem [hướng dẫn Vật lý](PHYSICS.md) để tra cú pháp của các lệnh này.
