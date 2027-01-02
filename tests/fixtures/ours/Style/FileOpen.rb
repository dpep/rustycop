#--- {"source": "File.open(a)\nb = File.open(a)\n@b = File.open(a)\nb(File.open(a))\nFile.open(a).read\nFile.open(a) { }\nFile.open(a, &b)\n::File.open\nFile.open(a).b(File.open(a))\nb ||= File.open(a)\nFile.open(a).c = 1\nreturn File.open(a)\n"}
#--- {"source": "def a\n  File.open(b)\nend\ndef c\n  File.open(b)\n  1\nend\nif File.open(a)\n  File.open(b)\nend\n"}
#--- {"source": "a { File.open(b) }\n[File.open(a)]\nb = c, File.open(a)\n{ a: File.open(b) }\nFile.open(a)&.read\nFile&.open(a)\nA::File.open(a)\n"}
