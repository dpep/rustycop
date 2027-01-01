a = <<A
one
two
A
<<~A
  one
    two #{b} three

  four
A
<<~A
  #{a} one
  two
A
<<~A
    #{a}
  #{b}
A
<<~A
A
<<A
A
<<~A

  one
A
<<~'A'
  one #{a}
  two\
  three
A
<<~A
  one \
  two
  three\n four
A
<<-A.strip
  one
  A
foo(<<~A, <<~B, 1)
  a
A
  b #{c}
  d
B
<<~`A`
  ls
A
<<~A
  one
A
<<"A B"
é one
A B
<<~A.lines.map { |l| l }
  one	two
	three
A
foo <<~A do |x|
  one
A
  x
end
<<~A
  #{<<~B}
    inner
  B
  outer
A
<<A
#{a}
A
<<~A
  a\tb
  \  c
A
