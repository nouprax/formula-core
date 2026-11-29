# Math in text: $e^{i\pi} + 1 = 0$

Every sample renders this page. In running text, $a^2 + b^2 = c^2$ sits on
the baseline and takes the text's color, *even in emphasis: $\alpha + \beta$*,
and in [a link with $\sqrt{x}$ inside](https://example.com).

Tall and deep formulas push the lines apart: $\displaystyle \sum_{k=1}^{n} \frac{1}{k^2}$
and $\left(\frac{a}{b}\right)^{\frac{p}{q}}$ next to ordinary text, which
keeps its own spacing elsewhere in the paragraph.

A long in-line formula wraps where TeX allows, after relations and binary
operators: $f(x) = a_0 + a_1 x + a_2 x^2 + a_3 x^3 + a_4 x^4 + a_5 x^5 + a_6 x^6 + a_7 x^7 + a_8 x^8$,
and a discretionary times shows at a break: $(a + b)\*(c + d)\*(e + f)\*(g + h)\*(i + j)\*(k + l)$, but not after a tall piece on the same line: $\displaystyle\frac{a}{b}\*c$, nor after $(m + n)\*$ at the end of a formula unless the line breaks there.

Colors: $x + {\color{red} y} + {\color{blue} z}$, next to the inherited $w$.

$$
\begin{equation}
\int_0^\infty e^{-x^2}\,dx = \frac{\sqrt{\pi}}{2}
\label{gauss}
\end{equation}
$$

Equation $\eqref{gauss}$ is Gaussian, and $\eqref{square}$ refers to the next display.

$$
\begin{align}
(a + b)^2 &= a^2 + 2ab + b^2 \label{square} \\
(a - b)^2 &= a^2 - 2ab + b^2
\end{align}
$$

A forced break: $x = 1 \\ y = 2$; one that ends a formula, $z = 3 \\$
so this text starts a line; and a formula with an error: $\frac{a}$.

בעברית: הנוסחה $a + b = c$ באמצע טקסט מימין לשמאל.
