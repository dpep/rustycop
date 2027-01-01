#--- {"source": "a {\n  b }\na do\n  b end\na { |c|\n  b} # d\na(1) { |c| b\n  c }.d\n"}
#--- {"source": "a {\n  b; }\na {\n  b ; }\na do |x|\n  1 end\n"}
#--- {"source": "a {\n  _1 }\na {\n  it }\n->(a) {\n  b }\n"}
#--- {"source": "a {\n  b { c(<<-A) }}\n  d\n  A\na {\n  b { \n c(<<-A) }}\n  d\n  A\n"}
#--- {"source": "a {\n  c(<<-A).d }.e # é\n  d\n  A\na {\n  c(<<~A, 1) }\n  d\n  f\n  A\na {\n  c(<<~A, 1) }.b\n  d\n  A\n"}
#--- {"source": "a { |b|\n  c(b) # d\n  e } # f\n"}
