#--- {"source": "a(<<~A)\n  é\n    A\n\n  a b: <<~A,\n    b\nA\n    c: 1\n"}
#--- {"source": "foo\n  .a(<<-A)\n  b\nA\nfoo\n  .a(<<~A.b)\n  b\n A\n  a&.b(<<~A)\n  b\nA\n  a <<~A => b\n  c\nA\n"}
#--- {"source": "\ta = <<-A\n  b\n\tA\na = <<-A\n  b\n\t A\n"}
#--- {"source": "  a(b(<<~A))\n  c\n A\nfoo(1,\n  b(<<~A))\n  c\nA\nfoo(1,\n  b { <<~A })\n  c\nA\n"}
#--- {"source": "a = <<~\"É B\"\n  c\n   É B\nb = <<~`A`\n  c\n A\nc = <<A\n A\nA\n"}
#--- {"source": "a = <<~A + <<~B\n  a\n A\n  b\n  B\n"}
#--- {"source": "a(<<~A)\r\n  b\r\n  A\r\n"}
