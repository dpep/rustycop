#--- {"source": "<<~A\na\n  b\n\nA\n"}
#--- {"source": "  a(<<~A, <<-B, <<C, <<~`D`)\n  　é\n\n  A\nb\n  B\nc #{<<~E}\nd\nE\nC\n\td\n\nD\n"}
#--- {"others": {"Layout/LineLength": {"Enabled": true, "Max": 12, "AllowHeredoc": false}}, "source": "<<~A\na\n  bcdefghi\nA\n<<~A\na\n  bcdefgh\nA\n<<~A\néé\n  ééééééé\nA\n"}
#--- {"others": {"AllCops": {"ActiveSupportExtensionsEnabled": true}}, "source": "a = <<-A.squish\n      b\n   c\nA\n  a(<<A.squish!)\n b\nA\n<<A&.squish\n b\nA\n<<A.squish(1)\n b\nA\n"}
#--- {"why": "Carriage returns are left in the text.", "source": "<<~A\r\na\r\n\r\n  b\r\r\nA\r\n  <<-'B'\r\nc\r\n\r\n  B\r\n"}
#--- {"source": "<<~A\n\ta\n\t\tb\nA\n\t<<~A\n\ta\n\t\t  b\n\tA\n"}
#--- {"source": "<<C\n#{<<~E}\nE\nC\n", "ruby": "2.7"}
#--- {"source": "<<C\n#{<<E}\na\nE\nC\n", "ruby": "3.2"}
#--- {"source": "<<C\n#{<<E}\na\nE\nC\n"}
