#--- {"source": "File.zero?(a)\nFileTest.zero?(a)\nFile.size(a) == 0\nFile.size(a) >= 0\nFile.size(a) != 0\nFile.size(a).zero?\nFile.read(a).empty?\nFile.binread(a) == ''\nFile.read(a) != \"\"\n::File.read(a) >= ''\n"}
#--- {"source": "!File.size(a) == 0\n!File.size(a) >= 0\n!File.read(a) == ''\n!File.read(a) != ''\n!File.zero?(a)\n!File.size(a).zero?\n(!File.size(a)) == 0\n"}
#--- {"source": "File.zero?\nFile.zero?(a, b)\nFile.zero?(a) { }\nFile.read(a).empty? { }\nFile.read(a) == :\"\"\nFile.read(a) == '' ''\nFile.read(a) == <<A\nA\nFile.size(a) == '0'\nFile.size(a, b) == 0\nFile&.size(a) == 0\nFile.size(File.zero?(a)) == 0\nFile.zero? a\nA::File.zero?(a)\nFile.size(a).==(0, 1)\n"}
#--- {"source": "File.zero?(a)\n", "ruby": "2.3"}
