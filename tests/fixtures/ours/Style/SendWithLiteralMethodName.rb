#--- {"source": "a.public_send(:b, *c, &d)\na&.public_send(\"b\")\npublic_send :b\na.public_send(:b,\n  # c\n  d)\na.public_send :b, c\n"}
#--- {"source": "a.public_send(:b=, 1)\na.public_send(:class)\na.public_send(\"class\")\na.public_send(\"b c\")\na.public_send(:\"b#{c}\")\na.public_send(:é)\na.public_send(:b!)\na.public_send(:b) { }\na.public_send(:B, 1)\na.public_send\n"}
#--- {"source": "a.send(:b)\na.__send__(\"b\", 1)\na.public_send :b\nsend(:b?)\n", "config": {"AllowSend": false}}
