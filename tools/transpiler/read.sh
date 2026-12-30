#!/bin/sh
# Writes down the pinned Java of Via as trees that know their types
set -e
cd "$(dirname "$0")/../.."
T=target/transpiler
mkdir -p $T/classes
javac -nowarn -d $T/classes tools/transpiler/java/*.java $(find tools/transpiler/java/stubs -name '*.java')
(cd upstream && find ViaVersion/common/src/main/java ViaVersion/api/src/main/java ViaBackwards/common/src/main/java ViaRewind/common/src/main/java -name '*.java' | sort) > $T/files.txt
java -Xmx1500m -cp $T/classes TreeWriter $T/files.txt upstream "$T/classes:target/oracle/viaproxy.jar" $T/tree.jsonl
