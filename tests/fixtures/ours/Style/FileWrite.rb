#--- {"source": "File.open(a, \"w\").write(b)\nFile.open(a, \"wb\") { |f| f.write(b) }\n::File.open(a, \"w+t\") { _1.write b }\nFile.open(a, \"w\") { it.write(b, c) }\nFile.open(a, \"w\", &:write)\nFile.open(a, \"w\") { |f| f.write(*b) }\nFile.open(a, \"w\") { |f| f.write(f) }\nFile.open(a, \"a\").write(b)\nb.write(File.open(a, \"w\"))\nFile.open(a, \"w\") { |f| f.write }\nFile.open(a).write(b)\nFile.open(a, \"w\", 1).write(b)\n"}
#--- {"source": "File.open(a, \"w\") do |f|\n  f.write(<<~B)\n    c\n  B\nend\nd\n"}
#--- {"source": "File.open(a, \"w\") do |f|\n  f.write(<<~B + <<~C)\n    b\n  B\n    c\n  C\nend.d\n"}
#--- {"source": "File.open(a, \"w\").write(<<~B)\n  c\nB\n"}
#--- {"source": "a(<<~A, File.open(b, \"w\") { |f|\n  a\nA\n  f.write(c) })\n"}
#--- {"source": "File.open(a, \"w\") do |f|\n  f.write(<<~B) # c\n    #{<<~C}\n      d\n    C\n  B\nend\n"}
#--- {"source": "File.open(a, \"w\") do |f|\n  f.write(<<~B)\n    c\n  B\nend + \"a\n\"\n"}
#--- {"source": "File.open(a, \"w\") do |f|\n  f.write(<<~B)\n    c\n  B\nend; File.open(d, \"w\") { |f| f.write(e) }\n"}
#--- {"source": "File.open(File.open(a, \"w\").write(b), \"w\").write(c)\n"}
#--- {"source": "File.open(a, \"w\") do |f|\n  f.write(b(<<~B) { |d|\n    c\n  B\n    d\n  })\nend\n"}
#--- {"source": "File.open(a, \"w\") do |f|\n  f.write(b) # c\nend\n"}
#--- {"source": "[File.open(a, \"w\") do |f|\n  f.write(<<~B)\n    c\n  B\nend, %w[a\n  b]]\n"}
#--- {"source": "File.open(a, \"w\") do |f|\n  f.write(`c`)\nend\nFile.open(a, \"w\") do |f|\n  f.write(<<~`B`)\n    c\n  B\nend\n"}
