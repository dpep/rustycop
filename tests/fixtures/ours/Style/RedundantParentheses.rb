#--- {"why":"To give a value to an attribute or an element is an assignment as well."}
(@é.a = 1 || b)
((é.a.b = 1 || c))
(a[0] = 1)
(a&.b = 1)
c((a.b = 1))
a.b = (c in d)
a[0] = (c in [d])
#--- {"why": "RuboCop compares the scope without as many of its last characters as the file has carriage returns.", "source": "class A\r\n  def same\r\n(foo)\r\n  end\r\nend\r\n"}
#--- {"why": "RuboCop compares the scope without as many of its last characters as the file has carriage returns.", "source": "(foo)\r\ny = (1)\r\n"}
#--- {"why": "What is cut off is only space.", "source": "def same = (foo );(a)\r\n"}
#--- {"why": "A `nil` child is not counted.", "source": "while (a !~ /b/[0] = 42); end\nif (a b) then end\nuntil (a + 1); b; end\n"}
#--- {"ruby":"2.7","why":"`+ 1.a` is `(+1).a` before Ruby 3.3"}
+ (1.a)
#--- {"ruby": "2.7", "source": "(\\\na)\nb\n(\\\nc)\n"}
