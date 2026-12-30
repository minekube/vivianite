import com.sun.source.tree.*;
import com.sun.source.util.JavacTask;
import com.sun.source.util.TreePath;
import com.sun.source.util.Trees;
import java.io.BufferedWriter;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import javax.lang.model.element.*;
import javax.lang.model.type.TypeKind;
import javax.lang.model.type.TypeMirror;
import javax.lang.model.util.Types;
import javax.tools.Diagnostic;
import javax.tools.DiagnosticCollector;
import javax.tools.JavaFileObject;
import javax.tools.SimpleJavaFileObject;
import javax.tools.ToolProvider;

/**
 * Writes the source of Via as trees that know their types: {@code TreeWriter <list of files> <folder with the sources> <class path> <output>}.
 *
 * One line of JSON for each class. An expression has its type, a call the class and the parameters of the method that Java really
 * chooses, a constant its value, and everything the line where it stands. src/java.ts describes the format.
 */
@SuppressWarnings("removal") // Newer compilers have other names for the positions
public final class TreeWriter {
    private static final String LIBRARIES = "com.viaversion.viaversion.libs.";

    private final Trees trees;
    private final Types types;
    private final javax.lang.model.util.Elements elements;
    private final StringBuilder out = new StringBuilder();

    private CompilationUnitTree unit;
    private LineMap lines;

    private TreeWriter(final JavacTask task) {
        trees = Trees.instance(task);
        types = task.getTypes();
        elements = task.getElements();
    }

    public static void main(final String[] args) throws Exception {
        final Path root = Path.of(args[1]).toAbsolutePath().normalize();
        final List<Path> files = Files.readAllLines(Path.of(args[0])).stream().map(root::resolve).toList();
        final var compiler = ToolProvider.getSystemJavaCompiler();
        final var problems = new DiagnosticCollector<JavaFileObject>();
        try (var manager = compiler.getStandardFileManager(problems, null, null)) {
            final var sources = new ArrayList<Source>();
            for (final Path file : files) sources.add(new Source(file));
            final var task = (JavacTask) compiler.getTask(null, manager, problems, List.of("-proc:none", "-nowarn", "-Xmaxerrs", "1000", "-cp", args[2],
                "-XDshould-stop.ifError=FLOW"), null, sources);
            final var units = new ArrayList<CompilationUnitTree>();
            task.parse().forEach(units::add);
            task.analyze();
            final var writer = new TreeWriter(task);
            try (BufferedWriter out = Files.newBufferedWriter(Path.of(args[3]))) {
                for (final CompilationUnitTree unit : units) writer.unit(unit, root.relativize(Path.of(unit.getSourceFile().toUri())).toString(), out);
            }
        }
        long errors = 0;
        for (final var problem : problems.getDiagnostics()) {
            if (problem.getKind() != Diagnostic.Kind.ERROR) continue;
            errors++;
            final var file = problem.getSource();
            System.err.println((file == null ? "" : root.relativize(Path.of(file.toUri())) + ":" + problem.getLineNumber() + ": ") + problem.getMessage(null).lines().findFirst().orElse(""));
        }
        System.err.println(files.size() + " files, " + errors + " errors");
    }

    /**
     * A file with the names of the libraries as they are in the jar of ViaProxy, where Via moves them into its own package.
     * With this the pinned jar is all that the compiler needs.
     */
    private static final class Source extends SimpleJavaFileObject {
        private final String text;

        private Source(final Path file) throws IOException {
            super(file.toUri(), Kind.SOURCE);
            text = Files.readString(file)
                .replace("it.unimi.dsi.fastutil.", LIBRARIES + "fastutil.")
                .replace("com.google.gson.", LIBRARIES + "gson.")
                .replace("org.yaml.snakeyaml.", LIBRARIES + "snakeyaml.");
        }

        @Override
        public CharSequence getCharContent(final boolean ignoreEncodingErrors) {
            return text;
        }
    }

    private void unit(final CompilationUnitTree unit, final String file, final BufferedWriter out) throws IOException {
        this.unit = unit;
        this.lines = unit.getLineMap();
        for (final Tree type : unit.getTypeDecls()) {
            if (!(type instanceof final ClassTree it)) continue;
            this.out.setLength(0);
            this.out.append("{\"file\":");
            text(file);
            this.out.append(",\"class\":");
            classTree(it, TreePath.getPath(unit, it));
            this.out.append('}');
            out.append(this.out).append('\n');
        }
    }

    // Writing

    private void text(final String text) {
        out.append('"');
        for (int i = 0; i < text.length(); i++) {
            final char c = text.charAt(i);
            if (c == '"' || c == '\\') out.append('\\').append(c);
            else if (c < 32 || c > 126) out.append(String.format("\\u%04x", (int) c));
            else out.append(c);
        }
        out.append('"');
    }

    private void open(final String kind, final Tree tree) {
        out.append("{\"k\":\"").append(kind).append("\",\"l\":").append(line(tree));
    }

    private long line(final Tree tree) {
        // A chain of calls stands where the name of its last call does
        final long at = tree instanceof final MethodInvocationTree call && call.getMethodSelect() instanceof final MemberSelectTree select
            ? trees.getSourcePositions().getEndPosition(unit, select) : trees.getSourcePositions().getStartPosition(unit, tree);
        return at < 0 ? 0 : lines.getLineNumber(at);
    }

    private long end(final Tree tree) {
        final long at = trees.getSourcePositions().getEndPosition(unit, tree);
        return at < 0 ? 0 : lines.getLineNumber(at);
    }

    private void put(final String key, final String value) {
        if (value == null) return;
        out.append(",\"").append(key).append("\":");
        text(value);
    }

    private void flag(final String key, final boolean value) {
        if (value) out.append(",\"").append(key).append("\":true");
    }

    private void put(final String key, final Tree tree, final TreePath parent) {
        if (tree == null) return;
        out.append(",\"").append(key).append("\":");
        node(tree, parent);
    }

    private void put(final String key, final Iterable<? extends Tree> all, final TreePath parent) {
        out.append(",\"").append(key).append("\":[");
        boolean first = true;
        for (final Tree it : all) {
            if (!first) out.append(',');
            first = false;
            node(it, parent);
        }
        out.append(']');
    }

    // Names of types and symbols

    private String name(final TypeMirror type) {
        if (type == null || type.getKind() == TypeKind.ERROR) return "?";
        return switch (type.getKind()) {
            case NONE, PACKAGE, EXECUTABLE -> null;
            default -> plain(type);
        };
    }

    /** With type arguments, without annotations */
    private static String plain(final TypeMirror type) {
        // javac counts what it captures, so the numbers are others in each run
        return type.toString().replaceAll("capture#\\d+", "capture").replaceAll("@[\\w.]+(\\([^)]*\\))? ?", "").replace(" ", "");
    }

    private String erased(final TypeMirror type) {
        return plain(types.erasure(type));
    }

    private static String owner(final Element element) {
        Element it = element.getEnclosingElement();
        while (it != null && !(it instanceof TypeElement)) it = it.getEnclosingElement();
        return it == null ? null : ((TypeElement) it).getQualifiedName().toString();
    }

    /** Whether the source says that it can be null. What it doesn't say is found out later. */
    private static boolean isNullable(final Element element, final TypeMirror type) {
        return java.util.stream.Stream.concat(element.getAnnotationMirrors().stream(), type.getAnnotationMirrors().stream())
            .anyMatch(it -> it.getAnnotationType().asElement().getSimpleName().contentEquals("Nullable"));
    }

    private void type(final TreePath path) {
        put("t", name(trees.getTypeMirror(path)));
    }

    private void constant(final Object value) {
        if (value == null) return;
        out.append(",\"c\":");
        if (value instanceof Boolean || value instanceof Integer || value instanceof Short || value instanceof Byte) out.append(value);
        else if (value instanceof final Character it) out.append((int) it);
        else text(value.toString()); // Long, Float and Double lose nothing as text
    }

    private void symbol(final TreePath path) {
        final Element element = trees.getElement(path);
        if (element == null) return;
        put("s", element.getKind().name().toLowerCase(java.util.Locale.ROOT));
        if (element.getKind().isField()) put("o", owner(element));
        if (element instanceof final TypeElement it) put("o", it.getQualifiedName().toString());
        flag("static", element.getModifiers().contains(Modifier.STATIC));
        if (element instanceof final VariableElement it) constant(it.getConstantValue());
    }

    private void method(final TreePath path) {
        if (!(trees.getElement(path) instanceof final ExecutableElement method)) return;
        put("o", owner(method));
        flag("static", method.getModifiers().contains(Modifier.STATIC));
        flag("varargs", method.isVarArgs());
        flag("nullable", isNullable(method, method.getReturnType()));
        signature(method);
    }

    private void signature(final ExecutableElement method) {
        out.append(",\"sig\":[");
        boolean first = true;
        for (final var it : method.getParameters()) {
            if (!first) out.append(',');
            first = false;
            text(erased(it.asType()));
        }
        out.append(']');
    }

    // Declarations

    private void classTree(final ClassTree tree, final TreePath path) {
        final var element = (TypeElement) trees.getElement(path);
        open("class", tree);
        out.append(",\"e\":").append(end(tree));
        put("n", element.getQualifiedName().toString().isEmpty() ? "" : element.getQualifiedName().toString());
        put("kind", element.getKind().name().toLowerCase(java.util.Locale.ROOT));
        put("super", name(element.getSuperclass()));
        out.append(",\"generics\":[");
        for (int i = 0; i < element.getTypeParameters().size(); i++) {
            if (i > 0) out.append(',');
            text(element.getTypeParameters().get(i).getSimpleName().toString());
        }
        out.append("],\"interfaces\":[");
        for (int i = 0; i < element.getInterfaces().size(); i++) {
            if (i > 0) out.append(',');
            text(plain(element.getInterfaces().get(i)));
        }
        out.append(']');
        put("members", tree.getMembers().stream().filter(it -> line(it) > 0 && !isGenerated(it, path)).toList(), path);
        out.append('}');
    }

    private boolean isGenerated(final Tree tree, final TreePath parent) {
        final Element element = trees.getElement(new TreePath(parent, tree));
        return element != null && elements.getOrigin(element) == javax.lang.model.util.Elements.Origin.MANDATED;
    }

    private void methodTree(final MethodTree tree, final TreePath path) {
        final var element = (ExecutableElement) trees.getElement(path);
        open("method", tree);
        out.append(",\"e\":").append(end(tree));
        put("n", element.getSimpleName().toString());
        put("t", plain(element.getReturnType()));
        flag("static", element.getModifiers().contains(Modifier.STATIC));
        flag("private", element.getModifiers().contains(Modifier.PRIVATE));
        flag("abstract", element.getModifiers().contains(Modifier.ABSTRACT));
        flag("nullable", isNullable(element, element.getReturnType()));
        signature(element);
        out.append(",\"overrides\":[");
        boolean first = true;
        for (final String it : overridden(element)) {
            if (!first) out.append(',');
            first = false;
            text(it);
        }
        out.append(']');
        put("params", tree.getParameters(), path);
        put("body", tree.getBody(), path);
        out.append('}');
    }

    /** The classes that declare the methods that this one overrides, the nearest one first */
    private List<String> overridden(final ExecutableElement method) {
        if (method.getKind() != ElementKind.METHOD || method.getModifiers().contains(Modifier.STATIC)) return List.of();
        final var found = new ArrayList<String>();
        final var type = (TypeElement) method.getEnclosingElement();
        final var open = new ArrayList<TypeMirror>(types.directSupertypes(type.asType()));
        for (int i = 0; i < open.size(); i++) {
            if (!(types.asElement(open.get(i)) instanceof final TypeElement above)) continue;
            for (final Element it : above.getEnclosedElements()) {
                if (it instanceof final ExecutableElement other && other.getSimpleName().equals(method.getSimpleName()) && elements.overrides(method, other, type)) {
                    final String name = above.getQualifiedName().toString();
                    if (!found.contains(name)) found.add(name);
                }
            }
            open.addAll(types.directSupertypes(open.get(i)));
        }
        return found;
    }

    private void variable(final VariableTree tree, final TreePath path) {
        open("var", tree);
        out.append(",\"e\":").append(end(tree));
        put("n", tree.getName().toString());
        final Element element = trees.getElement(path);
        if (element != null) {
            put("t", name(element.asType()));
            flag("nullable", isNullable(element, element.asType()));
            put("s", element.getKind().name().toLowerCase(java.util.Locale.ROOT));
            flag("static", element.getModifiers().contains(Modifier.STATIC));
            flag("final", element.getModifiers().contains(Modifier.FINAL));
            if (element instanceof final VariableElement it) constant(it.getConstantValue());
        }
        put("init", tree.getInitializer(), path);
        out.append('}');
    }

    // Statements and expressions

    private void node(final Tree tree, final TreePath parent) {
        final var path = new TreePath(parent, tree);
        switch (tree) {
            case final ParenthesizedTree it -> node(it.getExpression(), path);
            case final ClassTree it -> classTree(it, path);
            case final MethodTree it -> methodTree(it, path);
            case final VariableTree it -> variable(it, path);
            case final LiteralTree it -> {
                open("lit", it);
                type(path);
                constant(it.getValue());
                out.append('}');
            }
            case final IdentifierTree it -> {
                open("id", it);
                put("n", it.getName().toString());
                type(path);
                symbol(path);
                out.append('}');
            }
            case final MemberSelectTree it -> {
                open("sel", it);
                put("n", it.getIdentifier().toString());
                type(path);
                symbol(path);
                put("of", it.getExpression(), path);
                out.append('}');
            }
            case final MethodInvocationTree it -> {
                open("call", it);
                final var select = new TreePath(path, it.getMethodSelect());
                switch (it.getMethodSelect()) {
                    case final MemberSelectTree name -> {
                        put("n", name.getIdentifier().toString());
                        put("of", name.getExpression(), select);
                    }
                    case final IdentifierTree name -> put("n", name.getName().toString());
                    default -> throw new IllegalStateException(it.toString());
                }
                type(path);
                method(select);
                put("args", it.getArguments(), path);
                out.append('}');
            }
            case final NewClassTree it -> {
                open("new", it);
                type(path);
                method(path);
                put("args", it.getArguments(), path);
                put("body", it.getClassBody(), path);
                out.append('}');
            }
            case final NewArrayTree it -> {
                open("array", it);
                type(path);
                put("sizes", it.getDimensions(), path);
                if (it.getInitializers() != null) put("values", it.getInitializers(), path);
                out.append('}');
            }
            case final BinaryTree it -> {
                open("bin", it);
                put("op", operator(it.getKind()));
                type(path);
                put("a", it.getLeftOperand(), path);
                put("b", it.getRightOperand(), path);
                out.append('}');
            }
            case final UnaryTree it -> {
                open("un", it);
                put("op", operator(it.getKind()));
                type(path);
                put("a", it.getExpression(), path);
                out.append('}');
            }
            case final AssignmentTree it -> {
                open("assign", it);
                type(path);
                put("a", it.getVariable(), path);
                put("b", it.getExpression(), path);
                out.append('}');
            }
            case final CompoundAssignmentTree it -> {
                open("assign", it);
                put("op", operator(it.getKind()));
                type(path);
                put("a", it.getVariable(), path);
                put("b", it.getExpression(), path);
                out.append('}');
            }
            case final ConditionalExpressionTree it -> {
                open("cond", it);
                type(path);
                put("if", it.getCondition(), path);
                put("a", it.getTrueExpression(), path);
                put("b", it.getFalseExpression(), path);
                out.append('}');
            }
            case final TypeCastTree it -> {
                open("cast", it);
                type(path);
                put("a", it.getExpression(), path);
                out.append('}');
            }
            case final InstanceOfTree it -> {
                open("is", it);
                put("a", it.getExpression(), path);
                if (it.getPattern() != null) put("pattern", it.getPattern(), path);
                else put("type", name(trees.getTypeMirror(new TreePath(path, it.getType()))));
                out.append('}');
            }
            case final BindingPatternTree it -> node(it.getVariable(), path);
            case final ConstantCaseLabelTree it -> node(it.getConstantExpression(), path);
            case final DefaultCaseLabelTree it -> {
                open("default", it);
                out.append('}');
            }
            case final ArrayAccessTree it -> {
                open("at", it);
                type(path);
                put("a", it.getExpression(), path);
                put("i", it.getIndex(), path);
                out.append('}');
            }
            case final LambdaExpressionTree it -> {
                open("lambda", it);
                type(path);
                put("params", it.getParameters(), path);
                put("body", it.getBody(), path);
                out.append('}');
            }
            case final MemberReferenceTree it -> {
                open("ref", it);
                put("n", it.getName().toString());
                type(path);
                method(path);
                put("of", it.getQualifierExpression(), path);
                out.append('}');
            }
            case final BlockTree it -> {
                open("block", it);
                out.append(",\"e\":").append(end(it));
                flag("static", it.isStatic());
                put("all", it.getStatements(), path);
                out.append('}');
            }
            case final ExpressionStatementTree it -> {
                open("do", it);
                out.append(",\"e\":").append(end(it));
                put("a", it.getExpression(), path);
                out.append('}');
            }
            case final IfTree it -> {
                open("if", it);
                put("if", it.getCondition(), path);
                put("then", it.getThenStatement(), path);
                put("else", it.getElseStatement(), path);
                out.append('}');
            }
            case final ForLoopTree it -> {
                open("for", it);
                put("init", it.getInitializer(), path);
                put("while", it.getCondition(), path);
                put("next", it.getUpdate(), path);
                put("body", it.getStatement(), path);
                out.append('}');
            }
            case final EnhancedForLoopTree it -> {
                open("each", it);
                put("var", it.getVariable(), path);
                put("in", it.getExpression(), path);
                put("body", it.getStatement(), path);
                out.append('}');
            }
            case final WhileLoopTree it -> {
                open("while", it);
                put("while", it.getCondition(), path);
                put("body", it.getStatement(), path);
                out.append('}');
            }
            case final DoWhileLoopTree it -> {
                open("repeat", it);
                put("while", it.getCondition(), path);
                put("body", it.getStatement(), path);
                out.append('}');
            }
            case final ReturnTree it -> {
                open("return", it);
                out.append(",\"e\":").append(end(it));
                put("a", it.getExpression(), path);
                out.append('}');
            }
            case final YieldTree it -> {
                open("yield", it);
                put("a", it.getValue(), path);
                out.append('}');
            }
            case final ThrowTree it -> {
                open("throw", it);
                put("a", it.getExpression(), path);
                out.append('}');
            }
            case final BreakTree it -> jump("break", it, it.getLabel());
            case final ContinueTree it -> jump("continue", it, it.getLabel());
            case final LabeledStatementTree it -> {
                open("label", it);
                put("n", it.getLabel().toString());
                put("body", it.getStatement(), path);
                out.append('}');
            }
            case final SwitchTree it -> {
                open("switch", it);
                put("a", it.getExpression(), path);
                put("cases", it.getCases(), path);
                out.append('}');
            }
            case final SwitchExpressionTree it -> {
                open("choose", it);
                type(path);
                put("a", it.getExpression(), path);
                put("cases", it.getCases(), path);
                out.append('}');
            }
            case final CaseTree it -> {
                open("case", it);
                put("labels", it.getLabels(), path);
                put("guard", it.getGuard(), path);
                if (it.getCaseKind() == CaseTree.CaseKind.RULE) put("body", it.getBody(), path);
                else put("all", it.getStatements(), path);
                out.append('}');
            }
            case final TryTree it -> {
                open("try", it);
                put("with", it.getResources(), path);
                put("body", it.getBlock(), path);
                put("catches", it.getCatches(), path);
                put("finally", it.getFinallyBlock(), path);
                out.append('}');
            }
            case final CatchTree it -> {
                open("catch", it);
                // The variable has the type that all of them share
                if (it.getParameter().getType() instanceof final UnionTypeTree types) put("types", types.toString());
                put("var", it.getParameter(), path);
                put("body", it.getBlock(), path);
                out.append('}');
            }
            case final EmptyStatementTree it -> {
                open("nothing", it);
                out.append('}');
            }
            // Names of types where an expression could stand
            case final ParameterizedTypeTree it -> typeName(it, path);
            case final ArrayTypeTree it -> typeName(it, path);
            case final PrimitiveTypeTree it -> typeName(it, path);
            case final AnnotatedTypeTree it -> typeName(it, path);
            default -> {
                // Whoever reads the tree has to refuse it
                open("unknown", tree);
                put("n", tree.getKind().name());
                out.append('}');
            }
        }
    }

    private void typeName(final Tree tree, final TreePath path) {
        open("type", tree);
        type(path);
        out.append('}');
    }

    private void jump(final String kind, final Tree tree, final javax.lang.model.element.Name label) {
        open(kind, tree);
        if (label != null) put("n", label.toString());
        out.append('}');
    }

    private static String operator(final Tree.Kind kind) {
        return switch (kind) {
            case PLUS, PLUS_ASSIGNMENT, UNARY_PLUS -> "+";
            case MINUS, MINUS_ASSIGNMENT, UNARY_MINUS -> "-";
            case MULTIPLY, MULTIPLY_ASSIGNMENT -> "*";
            case DIVIDE, DIVIDE_ASSIGNMENT -> "/";
            case REMAINDER, REMAINDER_ASSIGNMENT -> "%";
            case LEFT_SHIFT, LEFT_SHIFT_ASSIGNMENT -> "<<";
            case RIGHT_SHIFT, RIGHT_SHIFT_ASSIGNMENT -> ">>";
            case UNSIGNED_RIGHT_SHIFT, UNSIGNED_RIGHT_SHIFT_ASSIGNMENT -> ">>>";
            case AND, AND_ASSIGNMENT -> "&";
            case OR, OR_ASSIGNMENT -> "|";
            case XOR, XOR_ASSIGNMENT -> "^";
            case CONDITIONAL_AND -> "&&";
            case CONDITIONAL_OR -> "||";
            case EQUAL_TO -> "==";
            case NOT_EQUAL_TO -> "!=";
            case LESS_THAN -> "<";
            case LESS_THAN_EQUAL -> "<=";
            case GREATER_THAN -> ">";
            case GREATER_THAN_EQUAL -> ">=";
            case BITWISE_COMPLEMENT -> "~";
            case LOGICAL_COMPLEMENT -> "!";
            case PREFIX_INCREMENT -> "++x";
            case PREFIX_DECREMENT -> "--x";
            case POSTFIX_INCREMENT -> "x++";
            case POSTFIX_DECREMENT -> "x--";
            default -> throw new IllegalStateException(kind.name());
        };
    }
}
