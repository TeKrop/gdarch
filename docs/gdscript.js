// Colors ```gdscript blocks. mdBook's bundled highlight.js (10.1.1) has no
// GDScript grammar, and book.js highlights every block before this file loads,
// so it registers one and highlights the GDScript blocks again.
hljs.registerLanguage('gdscript', (hljs) => ({
    name: 'GDScript',
    aliases: ['gd'],
    keywords: {
        keyword:
            'if elif else for while match when break continue pass return ' +
            'class class_name extends is in as and or not self super signal ' +
            'func static const enum var await breakpoint preload assert',
        built_in:
            'void bool int float String StringName NodePath Array Dictionary ' +
            'Callable Signal Variant Object Vector2 Vector2i Vector3 Vector3i ' +
            'Vector4 Vector4i Color Rect2 Rect2i Transform2D Transform3D Basis ' +
            'Quaternion print push_error push_warning load range len typeof',
        literal: 'true false null PI TAU INF NAN',
    },
    contains: [
        hljs.HASH_COMMENT_MODE,
        hljs.QUOTE_STRING_MODE,
        hljs.APOS_STRING_MODE,
        hljs.C_NUMBER_MODE,
        // Annotations: @export, @onready, @tool. Not 'meta': tomorrow-night,
        // the coal and navy theme, leaves it uncolored.
        { className: 'keyword', begin: /@[A-Za-z_]\w*/ },
        // Node paths: $Player, %Score.
        { className: 'symbol', begin: /[$%][A-Za-z_][\w/]*/ },
        {
            className: 'function',
            beginKeywords: 'func',
            end: /\(/,
            excludeEnd: true,
            contains: [hljs.UNDERSCORE_TITLE_MODE],
        },
        // Class names, by Godot's PascalCase convention.
        { className: 'type', begin: /\b[A-Z][a-z]\w*\b/ },
    ],
}));

document.querySelectorAll('code.language-gdscript').forEach((block) => hljs.highlightBlock(block));
