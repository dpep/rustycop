#--- {"source": "File.open(a).read\nFile.open(a, \"rb\").read\n::File.open(a, \"r+t\", &:read)\nFile.open(a, &:read)\nFile.open(a) { |f| f.read }\nFile.open(a, \"r+b\") { _1.read }\nFile.open(a) { it.read }\nFile.open(a) do |f|\n  f.read\nend\n"}
#--- {"source": "File.open(a, \"w\").read\nFile.open(a).read(1)\nFile.open(a) { |f| g.read }\nFile.open(a) { |f, g| f.read }\nFile.open(a, mode: \"r\").read\nFile.open(a, \"r\", 1).read\nFile.open.read\nFile&.open(a).read\nFile.open(a)&.read\nB::File.open(a).read\nFile.open(a) { |f| f&.read }\nFile.open(a) { }\nFile.open(a, \"r\", &:write)\n"}
#--- {"source": "File.open(\"a\", \"r\")\n  .read\n  .b\n"}
#--- {"source": "File.open(&:read).read\nFile.open(*a, \"r\").read\nFile.open a, &:read\nb File.open(a).read\n"}
