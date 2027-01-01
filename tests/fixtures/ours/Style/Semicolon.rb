#---
foo(a: 1); bar
f = {a:, b:}; g
foo(a:);
foo b: 1, a:;
foo a: 1;
"#{foo;}" ; x
foo { a; }
foo { ; a }
foo {; a; }
-> { a; b; }
x = (a; b)
/a/; /b;/i ;
'a;b';
%w[a; b];
`a;`;
a;;
def a; end
def b; 1 end
def c; 1; end
def d() = 1;
class A; end; class B; a; end
begin; a; end
1;
-1; -a;
a ? b : c;
x[1];
a = 1..; b
a = 1...;
#--- {"why":"A token counts as the line's last by its type and text, which another one may have too."}
a;b;a
-1;-1
;
;;
a 1;a 1;
"a;#{1;}b";"c";
"#{1;2}"
"a#{x}";
:a;:"b";:'c;';
%(a;b);
/a#{1;}/;
<<~A;
  b;c
  #{d;}
A
f <<~A; g
  b;
A
a; # b;
# c;
#--- {"config":{"AllowAsExpressionSeparator":true}}
a; b
a;
def a; b; end
#---
foo a:;
bar
#---
foo b: 1, a:;
bar.foo a:;
1
#---
a <<~A; b
  c
A
a { <<~A; }
  c
A
a {; <<~A }
  c
A
"#{<<~A;}"
  c
A
a(<<~A); b; c
  d #{e;} #{;f}
A
a(<<~A
  b
A
);
<<~A;
  b;
A
#---
"\
#{;a}"
#--- {"source":";"}
#---
"\
 b#{;a}"
