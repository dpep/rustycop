#--- {"source": "-> { nil }"}
#--- {"source": "->(a) { nil }"}
#--- {"source": "lambda { nil }"}
#--- {"source": "lambda do nil end"}
#--- {"source": "lambda do |a| nil end"}
#--- {"source": "proc { nil }"}
#--- {"source": "Proc.new { nil }"}
#--- {"source": "::Proc.new { nil }"}
#--- {"source": "proc { next }"}
#--- {"source": "proc { next nil }"}
#--- {"source": "proc { return nil }"}
#--- {"source": "proc { break nil }"}
#--- {"source": "-> { return nil }"}
#--- {"source": "-> { break nil }"}
#--- {"source": "-> { next nil, 1 }"}
#--- {"source": "-> { return }"}
#--- {"source": "-> { next (nil) }"}
#--- {"source": "-> { () }"}
#--- {"source": "-> do\n  nil\nend"}
#--- {"source": "-> do\n  nil # a\nend"}
#--- {"source": "-> do nil\nend"}
#--- {"source": "-> do\n  nil end"}
#--- {"source": "-> do # a\n  nil\n\nend"}
#--- {"source": "->() {\n  nil }"}
#--- {"source": "-> { # a\n  nil }"}
#--- {"source": "a.lambda { nil }"}
#--- {"source": "a&.proc { nil }"}
#--- {"source": "proc(1) { nil }"}
#--- {"source": "-> {nil}"}
#--- {"source": "-> { nil; }"}
#--- {"source": "lambda { |a| nil }.b"}
#--- {"source": "-> {\n  nil; }"}
#--- {"source": "-> {\n  return nil\n}"}
#--- {"source": "-> { nil }\nlambda { |a| nil }\nA.new { nil }\n::Proc.new do nil end\na.proc { nil }\na.lambda { nil }\nproc { next nil }\n"}
